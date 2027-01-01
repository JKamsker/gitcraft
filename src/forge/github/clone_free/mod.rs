//! GitHub's side of a review without a clone (see `forge::clone_free`), through `gh api`.

mod parse;
#[cfg(test)]
mod tests;

use crate::forge::cli::api;
use crate::forge::clone_free::{FilesPage, ReadError};
use crate::forge::discovery::{DiscoveryError, Response};
use crate::forge::{Hosting, Provider};
use crate::i18n::text;
use crate::pr_post::Target;
use crate::pull_request::PrDetails;

const JSON: &str = "application/vnd.github+json";
/// Not `raw+json`: `gh` takes that for JSON and rewrites control characters in it, which breaks
/// any file that isn't text.
const RAW: &str = "application/vnd.github.raw";
/// A page of files holds the patch of each, so its size is bounded by their number too.
const PER_PAGE: u32 = 50;
/// GitHub lists no more files than this of a pull request, however many it changes.
const MAX_FILES: u32 = 3000;
const LIST_LIMIT: usize = 16 * 1024 * 1024;
/// A file is shown up to this size.
const FILE_LIMIT: usize = 2 * 1024 * 1024;

/// The answer to `endpoint` if it is one, else what its status means.
fn get(
    hosting: &Hosting,
    endpoint: &str,
    accept: &str,
    limit: usize,
) -> Result<Response, ReadError> {
    let response = api::get(hosting, endpoint, accept, limit)?;
    match super::discovery::response::status(&response) {
        Ok(_) => Ok(response),
        Err(error) => Err(refusal(&response, error)),
    }
}

fn refusal(response: &Response, error: DiscoveryError) -> ReadError {
    let message = parse::message(&response.body);
    match error {
        DiscoveryError::RateLimited { retry_at } => ReadError::RateLimited { retry_at },
        // A secondary limit can come without any header that says so.
        _ if matches!(response.status, 403 | 429)
            && message.to_lowercase().contains("rate limit") =>
        {
            ReadError::RateLimited { retry_at: None }
        }
        DiscoveryError::AuthRefused => ReadError::Refused,
        DiscoveryError::NotFound => ReadError::NotFound,
        DiscoveryError::Forbidden => ReadError::Forbidden(message),
        _ => ReadError::Other(format!("HTTP {}: {message}", response.status)),
    }
}

pub(in crate::forge) fn overview(
    hosting: &Hosting,
    number: u64,
) -> Result<(PrDetails, String), ReadError> {
    let endpoint = format!("repos/{}/pulls/{number}", hosting.path);
    parse::overview(&get(hosting, &endpoint, JSON, LIST_LIMIT)?.body, number)
}

pub(in crate::forge) fn files(
    hosting: &Hosting,
    number: u64,
    head: &str,
    page: u32,
) -> Result<FilesPage, ReadError> {
    let endpoint = format!(
        "repos/{}/pulls/{number}/files?per_page={PER_PAGE}&page={page}",
        hosting.path
    );
    let response = get(hosting, &endpoint, JSON, LIST_LIMIT)?;
    let files = parse::files(&response.body, head)?;
    let more = response
        .header("link")
        .is_some_and(|link| link.contains("rel=\"next\""));
    let next = (more && !files.is_empty() && page < MAX_FILES / PER_PAGE).then_some(page + 1);
    Ok(FilesPage { files, next })
}

pub(in crate::forge) fn merge_base(
    hosting: &Hosting,
    base: &str,
    head: &str,
) -> Result<String, ReadError> {
    // The files compared come with the first page only: none of them is needed here.
    let endpoint = format!(
        "repos/{}/compare/{base}...{head}?per_page=1&page=2",
        hosting.path
    );
    parse::merge_base(&get(hosting, &endpoint, JSON, LIST_LIMIT)?.body)
}

pub(in crate::forge) fn file(
    hosting: &Hosting,
    commit: &str,
    path: &str,
) -> Result<Vec<u8>, ReadError> {
    // The repository proposed to has the commits of a fork's pull request as well.
    let endpoint = format!(
        "repos/{}/contents/{}?ref={commit}",
        hosting.path,
        crate::pr_post::encode_path(path)
    );
    let response = get(hosting, &endpoint, RAW, FILE_LIMIT)?;
    // What isn't a file is described in JSON instead, whatever was asked for.
    match response.header("content-type") {
        Some(kind) if !kind.starts_with(RAW) => Err(ReadError::NotAFile),
        _ => Ok(response.body),
    }
}

pub(in crate::forge) fn conversation(
    hosting: &Hosting,
    number: u64,
    head: &str,
) -> Result<(PrDetails, Option<ReadError>), ReadError> {
    api::authorize(hosting)?;
    let pages = super::GitHub
        .pages()
        .ok_or_else(|| ReadError::Other("GitHub has no pull request page".into()))?;
    // Any folder does: the repository is named to `gh`, which isn't run in it.
    let mut details = pages
        .details(&std::env::temp_dir(), hosting, number)
        .map_err(|error| dated(hosting, api::said(hosting, &error)))?;
    let threads = details
        .inline_error
        .take()
        .map(|error| dated(hosting, api::said(hosting, &error)));
    if details.head_oid == head {
        Ok((details, threads))
    } else {
        Err(ReadError::Moved)
    }
}

/// Does `job` to the pull request `details`, with a login that may be used for its host.
pub(in crate::forge) fn say(
    hosting: &Hosting,
    details: &PrDetails,
    job: impl FnOnce(&dyn Target) -> Result<(), String>,
) -> Result<(), ReadError> {
    api::authorize(hosting)?;
    // As for the conversation, any folder does.
    let target = super::post::GitHubTarget::of(&std::env::temp_dir(), hosting, details)
        .ok_or_else(|| {
            ReadError::Other(text("repo-workflows-pr_review-pr-send-73ed2a2f").into())
        })?;
    job(&target).map_err(ReadError::Other)
}

/// A rate limit `gh` reported without its end: asking for that costs nothing of the limit.
fn dated(hosting: &Hosting, error: ReadError) -> ReadError {
    if error != (ReadError::RateLimited { retry_at: None }) {
        return error;
    }
    let retry_at = get(hosting, "rate_limit", JSON, FILE_LIMIT)
        .ok()
        .and_then(|response| parse::graphql_reset(&response.body));
    ReadError::RateLimited { retry_at }
}
