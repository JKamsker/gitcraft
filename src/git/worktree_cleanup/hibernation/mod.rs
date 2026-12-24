//! Hibernating a clean worktree (#173 item 5): its folder goes to recovery whole (see
//! [`super::recovery`]) and a record says which branch and commit it had, so that it can come
//! back at its place later. The branch stays, merged or not, and a ref of gitcraft's own keeps
//! the commit even if the branch is deleted or rewritten meanwhile.
//!
//! Nothing is deleted here. Purging the retained folder is a step of its own; after it, the
//! worktree still comes back, checked out again from the recorded commit.

mod restore;
mod store;

use std::path::{Path, PathBuf};

pub(crate) use restore::{Back, restore};
pub(crate) use store::Record;

use super::archive::Store;
use super::recovery::{plain_dir, root, vacant};
use super::{Blocker, Evidence, Inspection, Proof, Target, inspect, remove};
use crate::git;

/// A worktree looked at: what it holds, and what keeps it from being hibernated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    target: Target,
    pub found: Inspection,
    pub blockers: Vec<Blocker>,
}

/// What hibernating did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Hibernated,
    Kept(Vec<Blocker>),
    /// It is not as it was looked at.
    Changed,
}

/// A hibernated worktree, and how it would come back now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub record: Record,
    /// Its folder, retained in recovery; none once that was purged (or restored by hand).
    pub retained: Option<PathBuf>,
    /// Something is where it was: it can't come back there.
    pub occupied: bool,
    /// Why it would come back detached at its commit rather than on its branch.
    pub detached: Option<Detached>,
}

/// Why a worktree can't have its branch checked out as it had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Detached {
    /// The branch is at this commit now.
    Moved(String),
    Gone,
    /// The branch is checked out in the worktree there.
    Elsewhere(PathBuf),
}

/// Looks at the worktree at `path`; `in_use` is why the app knows it is in use, if it does.
pub(crate) fn look(repo: &Path, path: &Path, in_use: Option<String>) -> Result<Look, String> {
    let listed = if crate::remote::is_remote(repo) || crate::remote::is_remote(path) {
        Vec::new()
    } else {
        git::worktree_list(repo, None)?
    };
    let listed = (listed.into_iter()).find(|w| crate::remote::same_dir(path, &w.path));
    let (branch, head) = listed.map_or_else(Default::default, |w| (w.branch, w.head));
    let detached = branch.is_none();
    let target = Target {
        path: path.to_owned(),
        branch: branch.unwrap_or_default(),
        evidence: Evidence {
            base_ref: String::new(),
            proof: Proof::BranchKept,
            tip: head,
            describe: String::new(),
        },
        in_use,
    };
    let found = inspect(repo, &target)?;
    let mut blockers = found.blockers_with(false);
    if detached
        && !blockers
            .iter()
            .any(|b| matches!(b, Blocker::Missing | Blocker::Remote))
    {
        // There is no branch to come back to: said once, rather than that it is another one.
        blockers.retain(|b| !matches!(b, Blocker::BranchChanged | Blocker::Moved));
        blockers.push(Blocker::Detached);
    }
    if blockers.is_empty() && found.fingerprint.is_empty() {
        blockers.push(Blocker::Unfinished);
    }
    Ok(Look {
        target,
        found,
        blockers,
    })
}

/// Hibernates the worktree as `look` found it, `in_use` asked again just now.
pub(crate) fn hibernate(
    repo: &Path,
    look: &Look,
    in_use: Option<String>,
    now: i64,
) -> Result<Outcome, String> {
    if !look.blockers.is_empty() {
        return Ok(Outcome::Kept(look.blockers.clone()));
    }
    let target = Target {
        in_use,
        ..look.target.clone()
    };
    let mut record = Record::new(&target, &look.found, now);
    // First the ref: from here on the commit can't be lost, whatever happens to the branch.
    store::pin(repo, &record)?;
    let outcome = remove(repo, &target, &look.found, None, false);
    let super::Outcome::Removed { recovery, .. } = outcome else {
        store::unpin(repo, &record.id)?;
        return match outcome {
            super::Outcome::Kept(blockers) => Ok(Outcome::Kept(blockers)),
            super::Outcome::Failed(e) => Err(e),
            _ => Ok(Outcome::Changed),
        };
    };
    let directory = recovery.parent().map(Path::to_owned).unwrap_or(recovery);
    record.retained = (directory.file_name()).map(|n| n.to_string_lossy().into_owned());
    if let Err(e) = store::write(repo, &record) {
        // Unrecorded, it would only be found among the recoverable worktrees: put it back.
        Store::restore_recovery(repo, &directory).map_err(|also| format!("{e}. {also}"))?;
        store::unpin(repo, &record.id)?;
        return Err(e);
    }
    Ok(Outcome::Hibernated)
}

/// The hibernated worktrees, the latest first.
pub(crate) fn list(repo: &Path) -> Result<Vec<Listed>, String> {
    let records = store::read_all(repo)?;
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let worktrees = git::worktree_list(repo, None)?;
    let recovery = root(repo)?;
    Ok(records
        .into_iter()
        .map(|record| stand(repo, record, &recovery, &worktrees))
        .collect())
}

fn stand(repo: &Path, record: Record, recovery: &Path, worktrees: &[git::Worktree]) -> Listed {
    let retained = (record.retained.as_ref())
        .map(|name| recovery.join(name))
        .filter(|directory| plain_dir(&directory.join("tree")));
    // Git keeps the branch for a worktree whose folder is missing, too.
    let there = worktrees
        .iter()
        .find(|w| w.branch.as_deref() == Some(record.branch.as_str()));
    let detached = match (super::inspect::branch_tip(repo, &record.branch), there) {
        (None, _) => Some(Detached::Gone),
        (Some(tip), _) if tip != record.head => Some(Detached::Moved(tip)),
        (_, Some(there)) => Some(Detached::Elsewhere(there.path.clone())),
        _ => None,
    };
    Listed {
        occupied: !vacant(&record.path),
        retained,
        detached,
        record,
    }
}

/// The folders in recovery that are a hibernated worktree's: only [`restore`] knows which
/// branch and commit such a one comes back to.
pub(super) fn retained(repo: &Path) -> Result<Vec<String>, String> {
    let records = store::read_all(repo)?;
    Ok(records.into_iter().filter_map(|r| r.retained).collect())
}

/// Forgets the hibernated worktree `id`: its record and its ref. A folder still retained stays
/// among the recoverable worktrees.
pub(crate) fn forget(repo: &Path, id: &str) -> Result<(), String> {
    store::remove(repo, id)?;
    store::unpin(repo, id)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod unseen_tests;
