//! Analyzers a repository brings itself (issue #173 item 17): programs that read a request as
//! JSON on their input and answer with JSON on their output, whose findings and summaries are
//! shown beside a diff. The protocol is `docs/analyzer-protocol.md`; gitcraft speaks version
//! [`VERSION`] of it.
//!
//! - [`config`]: which analyzers there are, in a file of the repository. Anyone who can push
//!   writes it, so what runs is only what a [`config::Trusted`] gives, which exists only for the
//!   exact text the user trusted. Nothing here runs by itself.
//! - [`request`]: what an analyzer is told: the two revisions and the files that differ.
//!   Uncommitted changes are made a commit first, by who asks.
//! - [`response`]: what it may answer. An answer is taken whole or not at all, and only when it
//!   names the revisions it was asked about.
//! - [`run`]: one analyzer run as an owned process, ended at its timeout or when cancelled. One
//!   that fails says nothing about another.

pub(crate) mod config;
pub(crate) mod request;
mod response;
pub(crate) mod run;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// What requests and responses call the protocol.
const PROTOCOL: &str = "gitcraft-analyzer";
const VERSION: u32 = 1;

/// What the commit `head` of a request is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HeadKind {
    /// One of the repository's.
    #[default]
    Commit,
    /// What is staged, made a commit for the request.
    Staged,
    /// The files as they were on disk, made a commit for the request.
    WorkingTree,
}

/// The two commits compared, as full ids.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Revisions {
    /// `None`: everything in `head` is new (a root commit).
    pub base: Option<String>,
    pub head: String,
    pub kind: HeadKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Severity {
    Error,
    Warning,
    Info,
}

/// The side of the diff an annotation's lines are numbered on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Side {
    /// `head`'s file.
    #[default]
    New,
    /// `base`'s file.
    Old,
}

/// Something said of lines of a file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Annotation {
    /// The file as that side has it, `/` between names.
    pub path: String,
    pub side: Side,
    /// The first line, 1 being the file's first.
    pub line: u32,
    /// The last line; `line` for one line.
    pub end_line: u32,
    pub severity: Severity,
    pub rule: Option<String>,
    pub message: String,
    /// An `https:` or `http:` page about it.
    pub link: Option<String>,
}

impl Annotation {
    /// Its file and line, as they may be shown: a path can hold any character.
    pub(crate) fn place(&self) -> String {
        let path = response::shown(&self.path.replace('\n', " "), 1000);
        format!("{path}:{}", self.line)
    }
}

/// Something said of the whole comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Summary {
    pub title: String,
    pub text: String,
}

/// What an analyzer found: possibly nothing, which is not the same as no answer
/// ([`Failure`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// The program that found it and its version, as it calls itself.
    pub tool: Option<String>,
    pub summaries: Vec<Summary>,
    /// In the order of their files and lines, each once.
    pub annotations: Vec<Annotation>,
}

/// Why an analyzer gave no report. Whatever it is, nothing is known about the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// It can't analyze this comparison, and says why.
    Unsupported(String),
    /// It failed, and says why.
    Error(String),
    /// Its answer isn't one of the protocol, or is about other revisions.
    Malformed(String),
    /// It exited with this code (`None`: ended by a signal), saying this on its error output.
    Exited(Option<i32>, String),
    /// It ran longer than its timeout (in seconds) and was stopped.
    TimedOut(u64),
    /// It wasn't started: the file it is listed in is no longer the one trusted.
    Changed,
    /// The user stopped it.
    Cancelled,
    /// It couldn't be started, or its output couldn't be read.
    NotRun(String),
}

impl Failure {
    /// In words, in one line or a few.
    pub(crate) fn text(&self) -> String {
        use crate::i18n::{message, text};
        let detailed =
            |id: &str, detail: &str| message(id, &[("detail", detail.to_owned().into())]);
        match self {
            Self::Unsupported(why) if why.is_empty() => text("analyzer-unsupported").to_owned(),
            Self::Unsupported(why) => detailed("analyzer-unsupported-why", why),
            Self::Error(why) if why.is_empty() => text("analyzer-error").to_owned(),
            Self::Error(why) => detailed("analyzer-error-why", why),
            Self::Malformed(why) => detailed("analyzer-malformed", why),
            Self::Exited(code, said) => {
                let ended = match code {
                    Some(code) => message("analyzer-exited", &[("code", (*code).into())]),
                    None => text("analyzer-killed").to_owned(),
                };
                if said.is_empty() {
                    ended
                } else {
                    format!("{ended}\n{said}")
                }
            }
            Self::TimedOut(seconds) => {
                message("analyzer-timed-out", &[("seconds", (*seconds).into())])
            }
            Self::Changed => text("analyzer-changed").to_owned(),
            Self::Cancelled => text("analyzer-cancelled").to_owned(),
            Self::NotRun(why) => detailed("analyzer-not-run", why),
        }
    }
}
