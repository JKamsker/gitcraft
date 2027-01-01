//! Bringing a hibernated worktree back: its retained folder as it was, or, once that was
//! purged, its commit checked out again at the same place. It is on its branch only when the
//! branch is where it was and free; otherwise it is detached at the commit it had, never at
//! another one.

use std::path::Path;

use super::super::archive::Store;
use super::super::recovery::root;
use super::super::unseen::git_dir;
use super::{Detached, Record, off_branch, stand, store};
use crate::git;

/// How a worktree came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Back {
    /// Its retained folder came back, ignored files and all, rather than a new checkout.
    pub whole: bool,
    /// Why it is detached, if it is.
    pub detached: Option<Detached>,
    /// What git complained of although it is back.
    pub complaint: Option<String>,
}

/// In the private git folder of a worktree that is back, until restoring it is finished: its
/// record's id, and whether it came back whole. It goes with that worktree, so that another one
/// at the same place is never taken for it.
const MARK: &str = "gitcraft-hibernated";

/// Whether the worktree of `record` is back at its place already, though restoring it stopped
/// before its end; and if so, whether it came back whole.
pub(super) fn returned(record: &Record) -> Option<bool> {
    if !record.path.join(".git").is_file() {
        return None;
    }
    let mark = crate::safe_read::read_inside(&git_dir(&record.path).ok()?, MARK, 256)?;
    let mark = String::from_utf8(mark).ok()?;
    let (id, whole) = mark.split_once(' ')?;
    (id == record.id).then_some(whole == "whole")
}

/// Brings the hibernated worktree `id` back; seen to its end once begun, as [`super::hibernate`].
pub(crate) fn restore(repo: &Path, id: &str) -> Result<Back, String> {
    super::to_its_end(|| back(repo, id))
}

fn back(repo: &Path, id: &str) -> Result<Back, String> {
    let record = store::read(repo, id)?;
    let worktrees = git::worktree_list(repo, None)?;
    let now = stand(repo, record, &root(repo)?, &worktrees);
    if now.occupied {
        return Err(crate::i18n::message(
            "worktree-hibernate-occupied",
            &[("path", now.record.path.display().to_string().into())],
        ));
    }
    let before = returned(&now.record);
    let whole = before.unwrap_or(now.retained.is_some());
    let complaint = match &now.retained {
        _ if before.is_some() => None,
        Some(directory) => {
            // Before anything moves: where this can't be written, what comes after can't either.
            Store::restore_marked(repo, directory, |metadata| mark_whole(repo, id, metadata))?;
            None
        }
        None => check_out(repo, &now.record)?,
    };
    let mark = git_dir(&now.record.path)?.join(MARK);
    if returned(&now.record).is_none() {
        // A new checkout is detached at its commit already: without the mark, what fails from
        // here on leaves no more than an entry to forget.
        let how = if whole { "whole" } else { "new" };
        let _ = std::fs::write(&mark, format!("{id} {how}"));
    }
    // A hook that ran at the checkout can have made another one, whose files these are now.
    let at = || git::run(Some(&now.record.path), &["rev-parse", "HEAD"]);
    if before.is_none() && !whole && at()?.trim() != now.record.head {
        return Err(crate::i18n::message(
            "worktree-hibernate-moved",
            &[("path", now.record.path.display().to_string().into())],
        ));
    }
    let detached = if before.is_none() || untouched(repo, &now.record)? {
        settle(repo, &now.record)?
    } else {
        None
    };
    super::drop_record(repo, id)?;
    let _ = std::fs::remove_file(mark);
    Ok(Back {
        whole,
        detached,
        complaint,
    })
}

/// Marks the retained folder of the record `id`, whose private git folder is `metadata`, unless
/// deleting it was begun since it was found: what that left is not the worktree as it was. Both
/// hold the folder's lock.
fn mark_whole(repo: &Path, id: &str, metadata: &Path) -> Result<(), String> {
    if store::read(repo, id)?.purged {
        return Err(crate::i18n::text("worktree-hibernate-purged").into());
    }
    let mark = metadata.join(MARK);
    std::fs::write(&mark, format!("{id} whole")).map_err(|e| format!("{}: {e}", mark.display()))
}

/// Checks the commit of `record` out at its place, detached. What git complained of although the
/// worktree is there, most likely of a hook, is returned.
fn check_out(repo: &Path, record: &Record) -> Result<Option<String>, String> {
    let folder = record.path.to_string_lossy();
    git::prepare_worktree_folder(repo, &folder)?;
    let add = [
        "worktree",
        "add",
        "--quiet",
        "--detach",
        "--",
        &folder,
        &record.head,
    ];
    let complaint = git::run(Some(repo), &add).err();
    match complaint {
        // Git takes back a worktree it can't check out.
        Some(e) if !record.path.join(".git").is_file() => Err(e),
        complaint => Ok(complaint),
    }
}

/// Whether nobody worked in the worktree of `record` since it came back: its index and what it
/// has checked out are still as recorded. Otherwise both are theirs, and stay. So does a branch
/// that moved and has the very files of the record: they were committed there.
fn untouched(repo: &Path, record: &Record) -> Result<bool, String> {
    let here = Some(record.path.as_path());
    let staged = ["diff-index", "--cached", "--name-only", &record.head];
    if !git::run(here, &staged)?.is_empty() {
        return Ok(false);
    }
    let on = git::run_ok_codes(here, &["symbolic-ref", "--quiet", "HEAD"], &[0, 1])?;
    let at_commit = || git::run(here, &["rev-parse", "HEAD"]).map(|at| at.trim() == record.head);
    match on.trim().strip_prefix("refs/heads/") {
        Some(branch) if branch != record.branch => Ok(false),
        // One without a commit is a branch that is gone.
        Some(_) if super::super::inspect::branch_tip(repo, &record.branch).is_none() => Ok(true),
        Some(_) => {
            let staged = ["diff-index", "--cached", "--name-only", "HEAD"];
            Ok(at_commit()? || !git::run(here, &staged)?.is_empty())
        }
        None => at_commit(),
    }
}

/// Puts the worktree that is back on its branch, or detaches it where the branch is somewhere
/// else: its index and files are of the recorded commit, and git would show the difference as
/// changes made there. The branch is looked at now that it is back, and again once it is on it:
/// anyone can move the branch or check it out at any time.
fn settle(repo: &Path, record: &Record) -> Result<Option<Detached>, String> {
    let here = Some(record.path.as_path());
    let off = || -> Result<Option<Detached>, String> {
        let worktrees = git::worktree_list(repo, None)?;
        Ok(off_branch(repo, record, &worktrees))
    };
    let mut detached = off()?;
    if detached.is_none() {
        let branch = format!("refs/heads/{}", record.branch);
        git::run(here, &["symbolic-ref", "HEAD", &branch])?;
        detached = off()?;
    }
    if detached.is_some() {
        git::run(here, &["update-ref", "--no-deref", "HEAD", &record.head])?;
    }
    Ok(detached)
}

#[cfg(test)]
#[path = "restore_tests.rs"]
mod tests;
