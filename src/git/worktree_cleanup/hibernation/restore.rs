//! Bringing a hibernated worktree back: its retained folder as it was, or, once that was
//! purged, its commit checked out again at the same place. It is on its branch only when the
//! branch is where it was and free; otherwise it is detached at the commit it had, never at
//! another one.

use std::path::Path;

use super::super::archive::Store;
use super::super::recovery::root;
use super::{Detached, Listed, stand, store};
use crate::git;

/// How a worktree came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Back {
    /// Its retained folder came back, ignored files and all, rather than a new checkout.
    pub whole: bool,
    /// Why it is detached, if it is.
    pub detached: Option<Detached>,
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
    match &now.retained {
        Some(directory) => bring_back(repo, directory, &now)?,
        None => check_out(repo, &now)?,
    }
    super::drop_record(repo, id)?;
    Ok(Back {
        whole,
        detached: now.detached,
    })
}

fn bring_back(repo: &Path, directory: &Path, now: &Listed) -> Result<(), String> {
    Store::restore_recovery(repo, directory)?;
    if now.detached.is_none() {
        return Ok(());
    }
    // Its index and files are of the recorded commit. Left on a branch that is elsewhere now,
    // git would show the difference as changes made there.
    git::run(
        Some(&now.record.path),
        &["update-ref", "--no-deref", "HEAD", &now.record.head],
    )
    .map(drop)
}

fn check_out(repo: &Path, now: &Listed) -> Result<(), String> {
    let folder = now.record.path.to_string_lossy();
    git::prepare_worktree_folder(repo, &folder)?;
    let args = match now.detached {
        None => [
            "worktree",
            "add",
            "--quiet",
            "--",
            &folder,
            &now.record.branch,
        ]
        .to_vec(),
        Some(_) => [
            "worktree",
            "add",
            "--quiet",
            "--detach",
            "--",
            &folder,
            &now.record.head,
        ]
        .to_vec(),
    };
    git::run(Some(repo), &args).map(drop)
}
