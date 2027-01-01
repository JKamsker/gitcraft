//! Reading a pull request of a repository that has no clone here. Nothing of it needs a Git
//! directory: every read is one of the forge's API, bound to the pull request's commits as they
//! were first read, so that what is shown never mixes two versions of it. What the user says on
//! it is sent the same way. GitHub only.

#[cfg(all(test, unix))]
pub(crate) mod fake;

use super::{Forge, Hosting};
use crate::git::ChangedFile;
use crate::pr_post::Target;
use crate::pull_request::PrDetails;

/// Why something couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReadError {
    /// The forge's tool has no login for the host.
    SignIn {
        host: String,
    },
    /// The settings choose an account on another host.
    OtherAccount {
        account: String,
        on: String,
        host: String,
    },
    /// The login was refused: it expired or was revoked.
    Refused,
    /// The login may not read this; the server's words.
    Forbidden(String),
    /// It isn't there, or the login can't see it.
    NotFound,
    /// Too many requests; when they are taken again (Unix seconds), if the server said.
    RateLimited {
        retry_at: Option<u64>,
    },
    /// The pull request changed since it was opened.
    Moved,
    TooLarge,
    /// A folder, a submodule, or a link that leads nowhere.
    NotAFile,
    /// Offline is switched on.
    Offline(crate::network::Pause),
    Cancelled,
    Other(String),
}

/// A file the pull request changes, and its patch if the forge sent one: it leaves out those of
/// binary files and of changes too large.
#[derive(Clone, Debug)]
pub(crate) struct ReviewFile {
    pub file: ChangedFile,
    pub patch: Option<String>,
}

/// One page of the changed files.
#[derive(Debug, Default)]
pub(crate) struct FilesPage {
    pub files: Vec<ReviewFile>,
    pub next: Option<u32>,
}

/// Where a pull request without a clone is read from, with the connection it was opened with.
impl ReadError {
    /// Before the same is asked again: what is known of the login that it was about is not.
    pub(crate) fn retried(&self) {
        if let Self::SignIn { host } = self {
            super::cli::api::ask_login_again(host);
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub hosting: Hosting,
    pub number: u64,
    connection: u64,
}

impl Source {
    /// `None` where gitcraft can't review without a clone: another forge than GitHub, or a
    /// server `gh` can't reach (plain http, a port, a path before the repository's).
    pub(crate) fn new(hosting: Hosting, number: u64) -> Option<Self> {
        let plain = hosting.forge == Forge::GitHub
            && hosting.web.trim_end_matches('/') == format!("https://{}", hosting.host)
            && is_repository(&hosting.path);
        plain.then(|| Self {
            hosting,
            number,
            connection: crate::connections::generation(),
        })
    }

    /// Whether the connection settings are still those it was opened with: another account may
    /// not see what this one did.
    pub(crate) fn valid(&self) -> bool {
        self.connection != u64::MAX && self.connection == crate::connections::generation()
    }

    /// The same pull request, read with the connection settings of now.
    pub(crate) fn renewed(&self) -> Self {
        Self {
            connection: crate::connections::generation(),
            ..self.clone()
        }
    }

    /// As if the connection settings had changed since.
    #[cfg(all(test, unix))]
    pub(crate) fn outdate(&mut self) {
        self.connection = self.connection.wrapping_sub(1);
    }

    pub(crate) fn web_url(&self) -> String {
        self.web_url_at(&self.hosting.path)
    }

    /// [`Self::web_url`] under another name of the repository.
    pub(crate) fn web_url_at(&self, path: &str) -> String {
        let web = self.hosting.web.trim_end_matches('/');
        format!("{web}/{path}/pull/{}", self.number)
    }

    /// The addresses to clone the repository from: HTTPS, then SSH.
    pub(crate) fn clone_urls(&self) -> (String, String) {
        let Hosting {
            web, host, path, ..
        } = &self.hosting;
        (
            format!("{}/{path}.git", web.trim_end_matches('/')),
            format!("git@{host}:{path}.git"),
        )
    }

    fn ready(&self) -> Result<(), ReadError> {
        if let Some(pause) = crate::network::refused() {
            return Err(ReadError::Offline(pause));
        }
        if !self.valid() || crate::tasks::cancellation().is_cancelled() {
            return Err(ReadError::Cancelled);
        }
        Ok(())
    }

    /// The pull request itself, without what was said on it, and the repository it is in now
    /// (one renamed since the link was made answers under its new name).
    pub(crate) fn overview(&self) -> Result<(PrDetails, String), ReadError> {
        self.ready()?;
        super::github::clone_free::overview(&self.hosting, self.number)
    }

    /// The pull request in full: also its checks, commits, comments, reviews and threads.
    /// `head`: the commit the page shows. With it, why the threads are missing, if they are.
    pub(crate) fn conversation(
        &self,
        head: &str,
    ) -> Result<(PrDetails, Option<ReadError>), ReadError> {
        self.ready()?;
        super::github::clone_free::conversation(&self.hosting, self.number, head)
    }

    /// Page `page` (from 1) of the files changed at `head`.
    pub(crate) fn files(&self, head: &str, page: u32) -> Result<FilesPage, ReadError> {
        self.ready()?;
        super::github::clone_free::files(&self.hosting, self.number, head, page)
    }

    /// The commit the changes start from: what the left side of the patches is.
    pub(crate) fn merge_base(&self, base: &str, head: &str) -> Result<String, ReadError> {
        self.ready()?;
        super::github::clone_free::merge_base(&self.hosting, base, head)
    }

    /// The whole file `path` at `commit`.
    pub(crate) fn file(&self, commit: &str, path: &str) -> Result<Vec<u8>, ReadError> {
        self.ready()?;
        super::github::clone_free::file(&self.hosting, commit, path)
    }

    /// Does `job`, which says something on the pull request as `details` has it.
    pub(crate) fn say(
        &self,
        details: &PrDetails,
        job: impl FnOnce(&dyn Target) -> Result<(), String>,
    ) -> Result<(), ReadError> {
        self.ready()?;
        super::github::clone_free::say(&self.hosting, details, job)
    }
}

/// Whether `path` is an owner and a repository, in letters that can't leave the address they are
/// put into.
pub(super) fn is_repository(path: &str) -> bool {
    let named = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    path.split_once('/')
        .is_some_and(|(owner, name)| named(owner) && named(name))
}
