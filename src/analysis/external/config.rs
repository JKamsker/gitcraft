//! The analyzers of a repository, committed in [`FILE`], and the trust that lets them run.

use std::io::{Error, ErrorKind};
use std::path::Path;

use serde::Deserialize;

use crate::i18n::message;

/// Where a repository lists its analyzers, relative to its folder.
pub(crate) const FILE: &str = ".gitcraft/analyzers.json";
/// A larger file isn't read.
const MAX_BYTES: u64 = 64 * 1024;
/// More aren't taken from one repository.
const MAX_ANALYZERS: usize = 16;
/// How long an analyzer may run when the file doesn't say, and the longest it may say.
const TIMEOUT: u64 = 60;
const MAX_TIMEOUT: u64 = 600;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Analyzer {
    /// What it is called, unique in the file.
    pub name: String,
    /// The command `sh` runs at the top of the repository.
    pub command: String,
    /// Seconds it may run.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

fn default_timeout() -> u64 {
    TIMEOUT
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contents {
    analyzers: Vec<Analyzer>,
}

/// The file as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub text: String,
    /// The SHA-256 of `text`, in hex: what a trust is kept as.
    pub digest: String,
    /// The analyzers in it, or what is wrong with it.
    pub analyzers: Result<Vec<Analyzer>, String>,
}

/// The analyzers of a file whose exact text the user trusted. The only way to one is
/// [`File::trusted`], and only one's analyzers can be run ([`super::run::run`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trusted<'a>(&'a [Analyzer], &'a str);

impl<'a> Trusted<'a> {
    pub(crate) fn analyzers(self) -> impl Iterator<Item = Runnable> + 'a {
        let digest = self.1.to_owned();
        let runnable = move |a: &Analyzer| Runnable(a.clone(), digest.clone());
        self.0.iter().map(runnable)
    }
}

/// An analyzer that may be run, as long as the file is the one with this digest.
#[derive(Clone, Debug)]
pub(crate) struct Runnable(Analyzer, String);

impl Runnable {
    pub(crate) fn analyzer(&self) -> &Analyzer {
        &self.0
    }

    /// Whether the repository's file is still the one trusted: a checkout may have brought
    /// another, and other scripts with it. Or why it can't be read.
    pub(super) fn current(&self, repo: &Path) -> Result<bool, String> {
        Ok(read(repo)?.is_some_and(|file| file.digest == self.1))
    }
}

impl File {
    pub(crate) fn new(text: String) -> Self {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Self {
            digest,
            analyzers: parse(&text),
            text,
        }
    }

    /// What may run, when `digest` (what the user trusted last) is this very text's.
    pub(crate) fn trusted(&self, digest: Option<&str>) -> Option<Trusted<'_>> {
        let analyzers = self.analyzers.as_ref().ok()?;
        (digest == Some(self.digest.as_str())).then_some(Trusted(analyzers, &self.digest))
    }
}

fn parse(text: &str) -> Result<Vec<Analyzer>, String> {
    let contents: Contents = serde_json::from_str(text).map_err(|e| {
        // It can repeat a field's name, as long as the file allows.
        let error = super::response::one_line(&e.to_string());
        message("analyzer-file-invalid", &[("error", error.into())])
    })?;
    let analyzers = contents.analyzers;
    if analyzers.is_empty() || analyzers.len() > MAX_ANALYZERS {
        return Err(message(
            "analyzer-file-count",
            &[("max", (MAX_ANALYZERS as u64).into())],
        ));
    }
    for (i, analyzer) in analyzers.iter().enumerate() {
        let of = |id: &str| Err(message(id, &[("name", analyzer.name.clone().into())]));
        let name = &analyzer.name;
        if name.trim().is_empty() || name.len() > 80 || name.chars().any(super::response::unshown) {
            return Err(message(
                "analyzer-file-name",
                &[("number", (i as u64 + 1).into())],
            ));
        }
        if analyzers[..i].iter().any(|a| a.name == *name) {
            return of("analyzer-file-duplicate");
        }
        // What the user is shown before trusting it must be all there is.
        let hidden = |c: char| match c {
            '\n' | '\t' | ' ' => false,
            // A space that isn't one to the shell looks like one.
            c => super::response::unshown(c) || c.is_whitespace(),
        };
        if analyzer.command.trim().is_empty() || analyzer.command.chars().any(hidden) {
            return of("analyzer-file-command");
        }
        if !(1..=MAX_TIMEOUT).contains(&analyzer.timeout) {
            return Err(message(
                "analyzer-file-timeout",
                &[
                    ("name", analyzer.name.clone().into()),
                    ("max", MAX_TIMEOUT.into()),
                ],
            ));
        }
    }
    Ok(analyzers)
}

/// The file of the repository `repo` as it is in its folder now, on whichever machine that is;
/// `None` when it has none. A link isn't followed.
pub(crate) fn read(repo: &Path) -> Result<Option<File>, String> {
    let cant = |e: Error| message("analyzer-file-unread", &[("error", e.to_string().into())]);
    let bytes = match crate::remote::read_within(repo, FILE, MAX_BYTES) {
        Some(read) => read.map_err(cant)?,
        None => read_here(&repo.join(FILE)).map_err(cant)?,
    };
    bytes
        .map(|b| {
            String::from_utf8(b)
                .map(File::new)
                .map_err(|_| cant(Error::from(ErrorKind::InvalidData)))
        })
        .transpose()
}

fn read_here(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !meta.is_file() {
        return Err(Error::other(crate::i18n::text("analyzer-file-not-plain")));
    }
    if meta.len() > MAX_BYTES {
        return Err(Error::from(ErrorKind::FileTooLarge));
    }
    std::fs::read(path).map(Some)
}
