//! What an analyzer is told.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use super::{HeadKind, PROTOCOL, Revisions, VERSION};
use crate::git::{self, changed_lines::FileHunks};

/// The comparison to analyze, as a diff names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Comparison {
    /// A commit against its first parent.
    Commit(String),
    /// One commit against another.
    Range { from: String, to: String },
    /// What is staged, against the commit checked out.
    Staged,
    /// The files as they are on disk, against what is staged.
    Unstaged,
    /// The files as they are on disk, against a commit.
    Since(String),
}

#[derive(Serialize)]
struct Request<'a> {
    protocol: &'static str,
    version: u32,
    base: Option<&'a str>,
    head: &'a str,
    head_kind: HeadKind,
    files: Vec<File<'a>>,
}

#[derive(Serialize)]
struct File<'a> {
    path: &'a str,
    /// Where it was in `base`, for a renamed or copied file.
    old_path: Option<&'a str>,
    status: &'static str,
    binary: bool,
}

/// A request ready to be written to analyzers' input, and the revisions it is about.
#[derive(Clone, Debug)]
pub(crate) struct Prepared {
    pub revisions: Revisions,
    /// All that is asked but whether `head` is checked out, which can change until it is.
    request: serde_json::Value,
    /// Where each renamed file was in `base`, by its path in `head`.
    pub renamed: HashMap<String, String>,
}

fn file(f: &FileHunks) -> File<'_> {
    let status = if f.added {
        "added"
    } else if f.deleted {
        "deleted"
    } else if f.old_path.as_ref().is_none_or(|old| *old == f.path) {
        "modified"
    } else if f.copied {
        "copied"
    } else {
        "renamed"
    };
    File {
        path: &f.path,
        old_path: f
            .old_path
            .as_deref()
            .filter(|_| matches!(status, "copied" | "renamed")),
        status,
        binary: f.binary,
    }
}

impl Prepared {
    /// What an analyzer that starts now in `repo` is asked.
    pub(super) fn json(&self, repo: &Path) -> Vec<u8> {
        let mut request = self.request.clone();
        let at = git::resolve(repo, "HEAD");
        request["head_checked_out"] = at.is_ok_and(|at| at == self.revisions.head).into();
        request.to_string().into_bytes()
    }
}

/// The commits a comparison of commits is of now; none for one of uncommitted changes.
pub(crate) fn resolve(repo: &Path, comparison: &Comparison) -> Result<Option<Revisions>, String> {
    let kind = HeadKind::Commit;
    Ok(Some(match comparison {
        Comparison::Staged | Comparison::Unstaged | Comparison::Since(_) => return Ok(None),
        Comparison::Commit(commit) => {
            let head = git::resolve(repo, commit)?;
            let line = git::run(
                Some(repo),
                &["rev-list", "--parents", "-n", "1", &head, "--"],
            )?;
            let base = line.split_whitespace().nth(1).map(str::to_owned);
            Revisions { base, head, kind }
        }
        Comparison::Range { from, to } => Revisions {
            base: Some(git::resolve(repo, from)?),
            head: git::resolve(repo, to)?,
            kind,
        },
    }))
}

/// Reads from git what the request for `revisions` says.
pub(crate) fn prepare(repo: &Path, revisions: &Revisions) -> Result<Prepared, String> {
    let files = match &revisions.base {
        Some(base) => git::changed_lines::read(repo, base, Some(&revisions.head), &[])?,
        None => git::changed_lines::of_commit(repo, &revisions.head)?.1,
    };
    let request = Request {
        protocol: PROTOCOL,
        version: VERSION,
        base: revisions.base.as_deref(),
        head: &revisions.head,
        head_kind: revisions.kind,
        files: files.iter().map(file).collect(),
    };
    let json = serde_json::to_value(&request).map_err(|e| e.to_string())?;
    let renamed = request.files.iter().filter(|f| f.status == "renamed");
    Ok(Prepared {
        revisions: revisions.clone(),
        renamed: renamed
            .filter_map(|f| Some((f.path.to_owned(), f.old_path?.to_owned())))
            .collect(),
        request: json,
    })
}
