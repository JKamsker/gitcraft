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
pub(super) use store::pin_own;

use super::archive::Store;
use super::files::real;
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
    /// Something else is where it was: it can't come back there.
    pub occupied: bool,
    /// It is back there already, but restoring it stopped before its end: that can be asked for
    /// again.
    pub returned: bool,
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
        hibernated: None,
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

/// Hibernates the worktree as `look` found it, `in_use` asked again just now. Once begun it is
/// seen to its end: closing the tab, which stops the git commands run for it, must not leave it
/// half way.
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
    to_its_end(|| put_away(repo, target, &look.found, now))
}

fn to_its_end<T>(work: impl FnOnce() -> T) -> T {
    crate::tasks::with_cancellation(crate::tasks::Cancellation::default(), work)
}

fn put_away(
    repo: &Path,
    mut target: Target,
    found: &Inspection,
    now: i64,
) -> Result<Outcome, String> {
    let mut record = Record::new(&target, found, now);
    target.hibernated = Some(record.id.clone());
    let target = &target;
    record.repositories = super::unseen::repositories(&target.path, &found.ignored);
    // First the refs and the record: from here on no commit can be lost, whatever happens to the
    // branch, and should this be cut short the worktree is still listed, with its folder.
    let noted = store::pin(repo, &record)
        .and_then(|()| pin_own(repo, &target.path, &record.id, &record.head))
        .and_then(|()| store::write(repo, &record));
    if let Err(e) = noted {
        drop_record(repo, &record.id)?;
        return Err(e);
    }
    let outcome = remove(repo, target, found, None, false);
    let super::Outcome::Removed { recovery, .. } = outcome else {
        drop_record(repo, &record.id)?;
        let moved = |b: &Blocker| matches!(b, Blocker::Moved | Blocker::BranchChanged);
        return match outcome {
            super::Outcome::Kept(blockers) if !blockers.iter().any(moved) => {
                Ok(Outcome::Kept(blockers))
            }
            super::Outcome::Failed(e) => Err(e),
            _ => Ok(Outcome::Changed),
        };
    };
    let directory = recovery.parent().map(Path::to_owned).unwrap_or(recovery);
    record.retained = (directory.file_name()).map(|n| n.to_string_lossy().into_owned());
    if let Err(e) = store::write(repo, &record) {
        // Unrecorded, it would only be found among the recoverable worktrees: put it back.
        Store::restore_recovery(repo, &directory).map_err(|also| format!("{e}. {also}"))?;
        drop_record(repo, &record.id)?;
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
    let returned = restore::returned(&record).is_some();
    Listed {
        occupied: !returned && !vacant(&record.path),
        returned,
        retained,
        detached: off_branch(repo, &record, worktrees),
        record,
    }
}

/// Why the branch of `record` can't be checked out as it was.
fn off_branch(repo: &Path, record: &Record, worktrees: &[git::Worktree]) -> Option<Detached> {
    // Git keeps the branch for a worktree whose folder is missing, too. One at its own place is
    // itself, on its way out or back, however its path is spelled: the folder may be away.
    let place = real(&record.path);
    let there = worktrees
        .iter()
        .find(|w| w.branch.as_deref() == Some(record.branch.as_str()) && real(&w.path) != place);
    match (super::inspect::branch_tip(repo, &record.branch), there) {
        (None, _) => Some(Detached::Gone),
        (Some(tip), _) if tip != record.head => Some(Detached::Moved(tip)),
        (_, Some(there)) => Some(Detached::Elsewhere(there.path.clone())),
        _ => None,
    }
}

/// The folders in recovery that are a hibernated worktree's: only [`restore`] knows which
/// branch and commit such a one comes back to.
pub(super) fn retained(repo: &Path) -> Result<Vec<String>, String> {
    let records = store::read_all(repo)?;
    Ok(records.into_iter().filter_map(|r| r.retained).collect())
}

/// Deletes the retained folder of the hibernated worktree `id`; `check_use` is asked last.
/// From the moment anything goes, the worktree counts as one to check out again: what a purge
/// that stops half way leaves is listed among the recoverable worktrees.
pub(crate) fn purge(
    repo: &Path,
    id: &str,
    check_use: impl FnOnce(&Path) -> Result<Option<String>, String>,
) -> Result<(), String> {
    let mut record = store::read(repo, id)?;
    let directory = (record.retained.take()).map(|name| root(repo).map(|root| root.join(name)));
    let directory = directory.ok_or_else(|| crate::i18n::text("worktree-hibernate-unknown"))??;
    record.purged = true;
    to_its_end(|| {
        Store::purge_recovery(repo, &directory, |path| {
            let in_use = check_use(path)?;
            if in_use.is_none() {
                store::write(repo, &record)?;
            }
            Ok(in_use)
        })
    })
}

/// Forgets the hibernated worktree `id`. Not while its folder is retained: only its record says
/// which commit that folder is of, and restored without it, it would be on a branch that moved.
pub(crate) fn forget(repo: &Path, id: &str) -> Result<(), String> {
    if let Some(name) = store::read(repo, id)?.retained
        && plain_dir(&root(repo)?.join(name).join("tree"))
    {
        return Err(crate::i18n::text("worktree-hibernate-still-kept").into());
    }
    drop_record(repo, id)
}

/// The refs first: while one is left the record is too, and this can be asked for again.
fn drop_record(repo: &Path, id: &str) -> Result<(), String> {
    store::unpin(repo, id)?;
    store::remove(repo, id)
}

#[cfg(test)]
mod cut_short_tests;
#[cfg(test)]
mod lasting_tests;
#[cfg(test)]
mod settle_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unseen_tests;
