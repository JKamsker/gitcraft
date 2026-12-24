//! A `gh api` read about a repository that has no clone here: its status and headers are kept,
//! also those of a refusal, so that a rate limit or a sign-in that is missing is told apart from
//! any other failure.

use super::*;
use crate::forge::clone_free::ReadError;
use crate::forge::discovery::{DiscoveryError, Response};

/// How long one read may take.
const READ_FOR: Duration = Duration::from_secs(45);
/// Room for the status line and the headers before the body.
const HEAD_ROOM: usize = 32 * 1024;

/// Whether the login of `gh` may be used for `hosting`. A link can name any host, and an inherited
/// `GH_ENTERPRISE_TOKEN` would go to whichever one is asked: only github.com, the account chosen in
/// the settings, or a host `gh` was signed in to by name are asked at all.
pub(in crate::forge) fn authorize(hosting: &Hosting) -> Result<(), ReadError> {
    match trusted_host(Forge::GitHub, "gh", &hosting.host) {
        Ok(true) => Ok(()),
        Ok(false) => Err(other_account(hosting).unwrap_or_else(|| sign_in(hosting))),
        Err(error) => Err(ReadError::Other(error)),
    }
}

/// The user may have signed in to `host` since `gh` was asked.
pub(in crate::forge) fn ask_login_again(host: &str) {
    forget_not_signed_in(Forge::GitHub, host);
}

/// The account chosen in the settings, if it is why `hosting` can't be asked.
fn other_account(hosting: &Hosting) -> Option<ReadError> {
    let account = crate::connections::current().choices.github;
    account.selected().then(|| ReadError::OtherAccount {
        account: account.user,
        on: account.host,
        host: hosting.host.clone(),
    })
}

fn sign_in(hosting: &Hosting) -> ReadError {
    ReadError::SignIn {
        host: hosting.host.clone(),
    }
}

/// `GET endpoint` of `hosting`'s API as `accept`, its body at most `limit` bytes. Any HTTP answer
/// is given back, whatever its status.
pub(in crate::forge) fn get(
    hosting: &Hosting,
    endpoint: &str,
    accept: &str,
    limit: usize,
) -> Result<Response, ReadError> {
    authorize(hosting)?;
    let accept = format!("Accept: {accept}");
    let args = [
        "api",
        "--include",
        "--method",
        "GET",
        "-H",
        &accept,
        "-H",
        "X-GitHub-Api-Version: 2022-11-28",
        endpoint,
    ];
    let here = std::env::temp_dir();
    let (cmd, start_error) =
        prepared("gh", "pull request", &here, hosting, &args).map_err(ReadError::Other)?;
    let options = crate::processes::Options {
        output_limit: limit + HEAD_ROOM,
        ..bounded_options(READ_FOR, None)
    };
    let output = dispatch(cmd, options, start_error, crate::processes::run_checked)
        .map_err(ReadError::Other)?;
    match output.stop_kind {
        None => {}
        Some(crate::processes::StopKind::Cancelled) => return Err(ReadError::Cancelled),
        Some(crate::processes::StopKind::Failed) if output.stdout.len() == limit + HEAD_ROOM => {
            return Err(ReadError::TooLarge);
        }
        Some(_) => {}
    }
    let output = output.complete().map_err(ReadError::Other)?;
    // `gh` ends with an error for a refusal too, after printing what the server answered.
    match discovery::parse(&output.stdout, limit) {
        // It printed the start of an answer it couldn't read to its end.
        Ok(response) if response.status < 300 && !output.status.success() => {
            // Not what it printed, which is part of that answer.
            let output = std::process::Output {
                stdout: Vec::new(),
                ..output
            };
            Err(said(hosting, &failure("gh", &output)))
        }
        Ok(response) => Ok(response),
        Err(DiscoveryError::Malformed) if output.stdout.starts_with(b"HTTP/") => {
            Err(ReadError::TooLarge)
        }
        Err(_) => Err(said(hosting, &failure("gh", &output))),
    }
}

/// What `gh` said without an answer from the server, or of a command whose answer it hides.
pub(in crate::forge) fn said(hosting: &Hosting, error: &str) -> ReadError {
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&["rate limit"]) {
        ReadError::RateLimited { retry_at: None }
    } else if has(&["http 401", "bad credentials"]) {
        ReadError::Refused
    } else if has(&["gh auth login"]) {
        sign_in(hosting)
    } else if has(&["could not resolve to a", "http 404"]) {
        ReadError::NotFound
    } else if has(&["http 403", "saml", "resource not accessible"]) {
        ReadError::Forbidden(error.to_owned())
    } else {
        ReadError::Other(error.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosting() -> Hosting {
        Hosting {
            forge: Forge::GitHub,
            host: "github.com".into(),
            path: "o/r".into(),
            web: "https://github.com".into(),
        }
    }

    #[test]
    fn what_gh_says_is_told_apart() {
        let read = |text: &str| said(&hosting(), text);
        assert_eq!(
            read("GraphQL: API rate limit exceeded for user ID 1. (repository)"),
            ReadError::RateLimited { retry_at: None }
        );
        // It ends by advising to sign in again, which is not that no login is there.
        assert_eq!(
            read(
                "HTTP 401: Bad credentials (https://api.github.com/graphql)\n\
                 Try authenticating with:  gh auth login"
            ),
            ReadError::Refused
        );
        assert_eq!(
            read("To get started with GitHub CLI, please run:  gh auth login"),
            ReadError::SignIn {
                host: "github.com".into()
            }
        );
        assert_eq!(
            read("GraphQL: Could not resolve to a PullRequest with the number of 9."),
            ReadError::NotFound
        );
        assert!(matches!(
            read("GraphQL: Resource protected by organization SAML enforcement."),
            ReadError::Forbidden(_)
        ));
        assert!(matches!(read("connection reset"), ReadError::Other(_)));
    }
}
