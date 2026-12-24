//! Bringing a hibernated worktree back: its retained folder as it was, or, once that was
//! purged, its commit checked out again at the same place. It is on its branch only when the
//! branch is where it was and free; otherwise it is detached at the commit it had, never at
//! another one.

use std::path::Path;

use super::super::archive::Store;
use super::super::recovery::root;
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
    let whole = now.retained.is_some();
    let complaint = match &now.retained {
        Some(directory) => {
            Store::restore_recovery(repo, directory)?;
            None
        }
        None => check_out(repo, &now.record)?,
    };
    let detached = settle(repo, &now.record)?;
    super::drop_record(repo, id)?;
    Ok(Back {
        whole,
        detached,
        complaint,
    })
}

/// Checks the commit of `record` out at its place, detached. What git complained of although the
/// worktree is there, most likely of a hook, is returned.
fn check_out(repo: &Path, record: &Record) -> Result<Option<String>, String> {
    let folder = record.path.to_string_lossy();
    git::prepare_worktree_folder(repo, &folder)?;
    let complaint = git::add_detached_worktree(repo, &folder, &record.head).err();
    match complaint {
        // Git takes back a worktree it can't check out.
        Some(e) if !record.path.join(".git").is_file() => Err(e),
        complaint => Ok(complaint),
    }
}

/// Puts the worktree that is back on its branch, or detaches it where the branch is somewhere
/// else: its index and files are of the recorded commit, and git would show the difference as
/// changes made there. The branch is looked at now that it is back, since anyone can move it
/// at any time.
fn settle(repo: &Path, record: &Record) -> Result<Option<Detached>, String> {
    let here = Some(record.path.as_path());
    let mut others = git::worktree_list(repo, None)?;
    others.retain(|w| !crate::remote::same_dir(&w.path, &record.path));
    let mut detached = off_branch(repo, record, &others);
    if detached.is_none() {
        let branch = format!("refs/heads/{}", record.branch);
        git::run(here, &["symbolic-ref", "HEAD", &branch])?;
        let args = ["rev-parse", "--verify", "--quiet", "HEAD"];
        let at = git::run_ok_codes(here, &args, &[0, 1])?;
        detached = match at.trim() {
            "" => Some(Detached::Gone),
            at if at != record.head => Some(Detached::Moved(at.to_owned())),
            _ => None,
        };
    }
    if detached.is_some() {
        git::run(here, &["update-ref", "--no-deref", "HEAD", &record.head])?;
    }
    Ok(detached)
}
