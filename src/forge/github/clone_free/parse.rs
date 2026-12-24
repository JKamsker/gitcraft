//! What GitHub's REST API answers about a pull request, read into what the page shows.

use serde_json::Value;

use super::super::login;
use crate::forge::Forge;
use crate::forge::clone_free::{ReadError, ReviewFile, is_repository};
use crate::git::ChangedFile;
use crate::pr_threads::PrExtras;
use crate::pull_request::{PrDetails, at, items, parse_time};

fn json(body: &[u8]) -> Result<Value, ReadError> {
    serde_json::from_slice(body).map_err(|error| {
        ReadError::Other(crate::i18n::message(
            "backend-unexpected-output-of-gh-e-24588e",
            &[("detail", error.to_string().into())],
        ))
    })
}

fn unexpected() -> ReadError {
    ReadError::Other(crate::i18n::text("clone-free-unexpected").to_owned())
}

/// The server's words in an answer that is an error.
pub(super) fn message(body: &[u8]) -> String {
    serde_json::from_slice::<Value>(body)
        .map(|v| at(&v, "/message").to_owned())
        .unwrap_or_default()
}

/// A commit's full hash: it goes into the addresses asked for next.
fn commit(v: &Value, pointer: &str) -> Result<String, ReadError> {
    let sha = at(v, pointer);
    if matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(sha.to_owned())
    } else {
        Err(unexpected())
    }
}

pub(super) fn overview(body: &[u8], number: u64) -> Result<(PrDetails, String), ReadError> {
    let v = json(body)?;
    let count = |key: &str| v.pointer(key).and_then(Value::as_u64).unwrap_or(0);
    let time = |key: &str| parse_time(at(&v, key)).unwrap_or(0);
    let flag = |key: &str| v.pointer(key).and_then(Value::as_bool).unwrap_or(false);
    let repository = at(&v, "/base/repo/full_name").to_owned();
    if count("/number") != number || !is_repository(&repository) {
        return Err(unexpected());
    }
    let head_repo = at(&v, "/head/repo/full_name");
    let details = PrDetails {
        forge: Some(Forge::GitHub),
        number,
        title: at(&v, "/title").to_owned(),
        body: at(&v, "/body").to_owned(),
        state: if flag("/merged") {
            "MERGED".to_owned()
        } else {
            at(&v, "/state").to_uppercase()
        },
        draft: flag("/draft"),
        author: login(&v, "/user/login"),
        url: at(&v, "/html_url").to_owned(),
        base_branch: at(&v, "/base/ref").to_owned(),
        base_oid: commit(&v, "/base/sha")?,
        head_branch: at(&v, "/head/ref").to_owned(),
        head_oid: commit(&v, "/head/sha")?,
        head_ref: format!("refs/pull/{number}/head"),
        created_at: time("/created_at"),
        updated_at: time("/updated_at"),
        additions: count("/additions"),
        deletions: count("/deletions"),
        changed_files: count("/changed_files"),
        labels: items(&v, "/labels")
            .iter()
            .map(|label| at(label, "/name").to_owned())
            .collect(),
        extras: PrExtras {
            head_repo: (!head_repo.is_empty()).then(|| head_repo.to_owned()),
            ..PrExtras::default()
        },
        ..PrDetails::default()
    };
    Ok((details, repository))
}

/// The files of one page, refused when they are those of another commit than `head`.
pub(super) fn files(body: &[u8], head: &str) -> Result<Vec<ReviewFile>, ReadError> {
    let v = json(body)?;
    v.as_array()
        .ok_or_else(unexpected)?
        .iter()
        .map(|item| {
            // Every file says at which commit it is, and one the pull request deletes is at the
            // merge base.
            let listed = url::Url::parse(at(item, "/contents_url"))
                .ok()
                .and_then(|url| {
                    url.query_pairs()
                        .find(|(key, _)| key == "ref")
                        .map(|(_, value)| value.into_owned())
                });
            let deleted = at(item, "/status") == "removed";
            if !deleted && listed.is_some_and(|listed| listed != head) {
                return Err(ReadError::Moved);
            }
            file(item).ok_or_else(unexpected)
        })
        .collect()
}

fn file(v: &Value) -> Option<ReviewFile> {
    let path = at(v, "/filename");
    let status = match at(v, "/status") {
        "added" => 'A',
        "removed" => 'D',
        "renamed" => 'R',
        "copied" => 'C',
        "changed" => 'T',
        _ => 'M',
    };
    let count = |key: &str| {
        v.pointer(key)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
    };
    let old = at(v, "/previous_filename");
    let patch = v.get("patch").and_then(Value::as_str).map(str::to_owned);
    let (added, removed) = (count("/additions"), count("/deletions"));
    // It counts nothing in files it made no patch of: binary ones, and any at all once a pull
    // request is large.
    let counted = patch.is_some() || (added, removed) != (Some(0), Some(0));
    (!path.is_empty()).then(|| ReviewFile {
        file: ChangedFile {
            status,
            path: path.to_owned(),
            old_path: (!old.is_empty()).then(|| old.to_owned()),
            added: added.filter(|_| counted),
            removed: removed.filter(|_| counted),
        },
        patch,
    })
}

pub(super) fn merge_base(body: &[u8]) -> Result<String, ReadError> {
    commit(&json(body)?, "/merge_base_commit/sha")
}

/// When GraphQL requests are taken again, if they are used up.
pub(super) fn graphql_reset(body: &[u8]) -> Option<u64> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let graphql = v.pointer("/resources/graphql")?;
    (graphql.get("remaining")?.as_u64()? == 0)
        .then(|| graphql.get("reset")?.as_u64())
        .flatten()
}
