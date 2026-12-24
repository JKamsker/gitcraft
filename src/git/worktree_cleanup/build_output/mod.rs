//! Deleting the build output of a worktree (#173 item 5), and nothing else of it: the entries
//! Cargo itself named inside the `target` folder it made, which the next build makes again.
//! What is there and is not recognized (binaries' data, documentation, someone's notes) is
//! left alone and listed. The worktree may be dirty or unmerged: none of its files are
//! touched. What was previewed is read again, under Cargo's own lock, before anything goes.

mod names;
mod scan;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::inspect::registration_blockers;
use super::recovery::Folder;
use super::{Blocker, Footprint};
use crate::git;

/// Entries of one folder of `target` that Cargo named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub folder: PathBuf,
    pub names: Vec<OsString>,
}

/// What would be deleted, and what keeps it from being.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub scopes: Vec<Scope>,
    /// What deleting them gives back: a file also linked from outside them counts for nothing.
    pub size: Footprint,
    /// Entries left alone: not recognized as Cargo's. The first [`scan::LISTED`] of them.
    pub kept: Vec<PathBuf>,
    pub kept_count: usize,
    pub blockers: Vec<Blocker>,
    /// Over every file in the scopes: a build between the preview and the deletion changes it.
    fingerprint: String,
}

/// What a deletion did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// What it gave back, and the entries that could not be deleted, with why.
    Deleted {
        freed: Footprint,
        failed: Vec<(PathBuf, String)>,
    },
    Kept(Vec<Blocker>),
    /// It is not as it was previewed.
    Changed,
}

/// The build output of the worktree at `path`, `repo` being the worktree the tab shows and
/// `in_use` why the app knows the other one is in use.
pub(crate) fn inspect(repo: &Path, path: &Path, in_use: Option<&str>) -> Result<Plan, String> {
    read(repo, path, in_use, false).map(|(plan, _)| plan)
}

/// Deletes what `preview` listed, if it is all still so.
pub(crate) fn delete(
    repo: &Path,
    path: &Path,
    in_use: Option<&str>,
    preview: &Plan,
) -> Result<Outcome, String> {
    // Cargo's locks are held until the end: no build starts in between.
    let (now, _locks) = read(repo, path, in_use, true)?;
    if !now.blockers.is_empty() {
        return Ok(Outcome::Kept(now.blockers));
    }
    if now.fingerprint != preview.fingerprint || now.scopes != preview.scopes {
        return Ok(Outcome::Changed);
    }
    let mut failed = Vec::new();
    for scope in &now.scopes {
        match Folder::open(&scope.folder) {
            Ok(folder) => failed.extend(scope.names.iter().filter_map(|name| {
                let error = folder.remove(name).err()?;
                Some((scope.folder.join(name), error))
            })),
            Err(e) => failed.push((scope.folder.clone(), e)),
        }
    }
    let left = if failed.is_empty() {
        Footprint::default()
    } else {
        scan::target(&path.join("target")).size
    };
    Ok(Outcome::Deleted {
        freed: Footprint {
            files: now.size.files.saturating_sub(left.files),
            bytes: now.size.bytes.saturating_sub(left.bytes),
            complete: true,
        },
        failed,
    })
}

/// The plan as things are now, and Cargo's locks when nothing keeps the output and they are to
/// be held (`hold`). Only looking, they are given back at once: a build, or a second look, must
/// not wait for the first.
fn read(
    repo: &Path,
    path: &Path,
    in_use: Option<&str>,
    hold: bool,
) -> Result<(Plan, scan::Locks), String> {
    let blocked = |blockers| {
        let plan = Plan {
            blockers,
            ..Plan::default()
        };
        (plan, scan::Locks::default())
    };
    if crate::remote::is_remote(repo) || crate::remote::is_remote(path) {
        return Ok(blocked(vec![Blocker::Remote]));
    }
    let listed = git::worktree_list(repo, None)?;
    let Some(wt) = listed
        .iter()
        .find(|w| crate::remote::same_dir(path, &w.path))
    else {
        return Ok(blocked(vec![Blocker::Missing]));
    };
    let mut blockers = Vec::new();
    registration_blockers(wt, in_use, &mut blockers);
    if wt.bare || wt.prunable.is_some() || !path.is_dir() {
        return Ok(blocked(blockers));
    }
    let root = path.canonicalize().map_err(|e| e.to_string())?;
    let target = root.join("target");
    if !scan::made_by_cargo(&target) {
        blockers.push(Blocker::NoBuildOutput);
        return Ok(blocked(blockers));
    }
    let ours = not_ignored(&root)?;
    if ours > 0 {
        blockers.push(Blocker::BuildNotIgnored(ours));
        return Ok(blocked(blockers));
    }
    let mut locks = scan::lock(&target);
    if locks.is_none() {
        blockers.push(Blocker::Building);
    }
    locks = locks.filter(|_| hold);
    let mut plan = scan::target(&target);
    if plan.scopes.is_empty() {
        blockers.push(Blocker::NoBuildOutput);
    }
    if !plan.size.complete {
        blockers.push(Blocker::Unfinished);
    }
    plan.blockers = blockers;
    Ok((plan, locks.unwrap_or_default()))
}

/// How many files under `target` git tracks, or would list as untracked.
fn not_ignored(root: &Path) -> Result<usize, String> {
    let mut count = 0;
    for args in [
        &["ls-files", "-z", "--cached", "--", "target"][..],
        &[
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--",
            "target",
        ],
    ] {
        let out = git::run_bytes(Some(root), args)?;
        count += out.split(|b| *b == 0).filter(|f| !f.is_empty()).count();
    }
    Ok(count)
}

#[cfg(test)]
mod tests;
