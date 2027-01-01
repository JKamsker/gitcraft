//! Whole-tree recovery. Cleanup renames; only an explicit purge deletes content. The
//! worktree's private Git metadata (including its index) is retained beside the tree.
mod lock;
mod place;
mod purge;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Target;
use super::archive::{self, Store};
pub(super) use place::held;
pub(super) use purge::Folder;

#[derive(Serialize, Deserialize)]
struct Record {
    original: PathBuf,
    admin: PathBuf,
    branch: String,
    /// The hibernated worktree it is of, by its record's id.
    #[serde(default)]
    hibernated: Option<String>,
}

pub(super) struct Capture {
    pub directory: PathBuf,
    pub registered: PathBuf,
    record: Record,
    _operation: lock::Operation,
}

pub(super) fn root(repo: &Path) -> Result<PathBuf, String> {
    let common = archive::repository(repo)?.common_dir;
    let common = PathBuf::from(common);
    let root = common.join("gitcraft/recovery");
    for directory in [common.join("gitcraft"), root.clone()] {
        if let Ok(meta) = std::fs::symlink_metadata(directory)
            && !meta.is_dir()
        {
            return Err("Recovery area must use plain directories".into());
        }
    }
    Ok(root)
}

pub(super) fn vacant(path: &Path) -> bool {
    path.symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

pub(super) fn plain_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

impl Capture {
    pub fn move_tree(repo: &Path, target: &Target) -> Result<Self, String> {
        let root = root(repo)?;
        if !plain_dir(&target.path) {
            return Err("Worktree must be a plain directory".into());
        }
        if root.starts_with(target.path.canonicalize().map_err(|e| e.to_string())?) {
            return Err("Recovery area is inside the worktree".into());
        }
        // Resolve the registered spelling while the original still exists. After rename,
        // canonicalization cannot equate Windows short names/case or symlink ancestry.
        let registered = crate::git::worktree_list(repo, None)?
            .into_iter()
            .find(|wt| crate::remote::same_dir(&target.path, &wt.path))
            .ok_or("Worktree registration disappeared before capture")?
            .path;
        let admin = super::unseen::git_dir(&target.path)?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let common = PathBuf::from(archive::repository(repo)?.common_dir);
        if admin.parent() != Some(common.join("worktrees").as_path()) || !plain_dir(&admin) {
            return Err("Not a linked worktree's private Git directory".into());
        }
        place::belongs(&admin, &target.path)?;
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let directory = tempfile::Builder::new()
            .prefix("tree-")
            .tempdir_in(root)
            .map_err(|e| e.to_string())?
            .keep();
        // Hold exclusion before publishing a record that another window can discover.
        let operation = lock::acquire(
            directory.parent().ok_or("Missing recovery root")?,
            &directory,
        )?;
        let record = Record {
            original: target.path.clone(),
            admin,
            branch: target.branch.clone(),
            hibernated: target.hibernated.clone(),
        };
        let json = serde_json::to_vec(&record).map_err(|e| e.to_string())?;
        std::fs::write(directory.join("record.json"), json).map_err(|e| e.to_string())?;
        // A prune meanwhile (a pull request opened in another tab) would delete the index and
        // the reflog of a worktree whose folder is away.
        let held = place::hold(&record.admin)?;
        // No copy/delete fallback, including across devices. No TempDir destructor may
        // recursively delete this directory once it can contain user content.
        if let Err(e) = rename(&target.path, &directory.join("tree")) {
            if held {
                place::release(&record.admin);
            }
            return Err(e.to_string());
        }
        let captured = Self {
            directory,
            registered,
            record,
            _operation: operation,
        };
        // A relative link (`worktree.useRelativePaths`) leads nowhere from there.
        place::link(&captured.tree(), &captured.record.admin).map_err(|e| captured.rollback(&e))?;
        Ok(captured)
    }

    pub fn tree(&self) -> PathBuf {
        self.directory.join("tree")
    }

    /// Unregister this worktree without Git's destructive remove/prune: move its complete
    /// private metadata instead. Its branch and the common object database are unchanged.
    pub fn unregister(&self) -> Result<(), String> {
        let state = self.directory.join("git-state");
        std::fs::rename(&self.record.admin, &state).map_err(|e| e.to_string())?;
        place::release(&state);
        Ok(())
    }

    /// Best-effort rollback. Rename cannot overwrite a nonempty directory. On failure the
    /// retained copy stays discoverable and the error names its location.
    pub fn rollback(&self, error: &str) -> String {
        if vacant(&self.record.original)
            && std::fs::rename(self.tree(), &self.record.original).is_ok()
        {
            place::release(&self.record.admin);
            return error.to_owned();
        }
        format!("{error}. Full tree retained at {}", self.tree().display())
    }
}

/// A rename, tried for a while on Windows, where a program that is just ending or a scanner can
/// keep a folder from being moved for a moment. Never onto something: someone may have put it there
/// just now.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = if cfg!(windows) { 20 } else { 0 };
    loop {
        // Windows would put a folder in the place of a file.
        if !vacant(to) {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        match std::fs::rename(from, to) {
            Err(e) if tries > 0 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => tries -= 1,
            other => return other,
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn record(repo: &Path, directory: &Path) -> Result<Record, String> {
    let root = root(repo)?;
    if directory.parent() != Some(root.as_path())
        || !plain_dir(directory)
        || !directory
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("tree-"))
    {
        return Err("Invalid recovery item".into());
    }
    let bytes = crate::safe_read::read_inside(directory, "record.json", 64 << 10)
        .ok_or("Unreadable recovery record")?;
    let mut record: Record = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let parent = record.admin.parent().and_then(Path::file_name);
    let (Some(name), true) = (
        record.admin.file_name(),
        parent == Some("worktrees".as_ref()),
    ) else {
        return Err("Invalid recovery metadata".into());
    };
    // The item is in this repository's own Git directory, which may have been moved or renamed
    // since: only the name counts.
    let common = PathBuf::from(archive::repository(repo)?.common_dir);
    record.admin = common.join("worktrees").join(name);
    Ok(record)
}

/// The name of the whole folder in recovery that was put away for the hibernated worktree `id`,
/// whose record may not say so yet: it is noted there last.
pub(super) fn of_hibernated(repo: &Path, id: &str) -> Option<String> {
    let entries = std::fs::read_dir(root(repo).ok()?).ok()?.flatten();
    let mut found = entries.filter(|entry| {
        plain_dir(&entry.path().join("tree"))
            && record(repo, &entry.path()).is_ok_and(|r| r.hibernated.as_deref() == Some(id))
    });
    found.next()?.file_name().into_string().ok()
}

impl Store {
    /// Retained full trees, independent of the configurable ZIP location and quota. Those of
    /// hibernated worktrees are listed with them (see [`super::hibernation`]).
    pub fn recoveries(repo: &Path) -> Result<Vec<(PathBuf, String)>, String> {
        let root = root(repo)?;
        let mut out = Vec::new();
        if !root.exists() {
            return Ok(out);
        }
        let hibernated = super::hibernation::retained(repo)?;
        for entry in std::fs::read_dir(root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if hibernated
                .iter()
                .any(|name| entry.file_name() == name.as_str())
            {
                continue;
            }
            let directory = entry.path();
            if let Ok(record) = record(repo, &directory)
                && (plain_dir(&directory.join("tree")) || plain_dir(&directory.join("git-state")))
            {
                out.push((
                    directory,
                    format!("{} · {}", record.branch, record.original.display()),
                ));
            }
        }
        out.sort();
        Ok(out)
    }

    /// Restore the full tree and its index, refusing an occupied original path. The record
    /// stays behind on partial failure; no registration is restored without a retained tree.
    pub fn restore_recovery(repo: &Path, directory: &Path) -> Result<(), String> {
        Self::restore_marked(repo, directory, |_| Ok(()))
    }

    /// [`Self::restore_recovery`], with `mark` given the worktree's private Git metadata, wherever
    /// that is, before the tree moves. Where it fails, nothing moves.
    pub fn restore_marked(
        repo: &Path,
        directory: &Path,
        mark: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let _operation = lock::acquire(&root(repo)?, directory)?;
        let mut record = record(repo, directory)?;
        let tree = directory.join("tree");
        if !plain_dir(&tree) || !vacant(&record.original) {
            return Err(
                "Original path is occupied or the retained tree is unavailable; recovery kept"
                    .into(),
            );
        }
        let state = directory.join("git-state");
        if plain_dir(&state) {
            // Git removes the folder of the registrations with the last of them.
            if let Some(registrations) = record.admin.parent() {
                std::fs::create_dir_all(registrations).map_err(|e| e.to_string())?;
            }
            place::register(directory, &mut record)?;
            mark(&state)?;
        } else {
            // Git still has the metadata: putting it away stopped half way.
            if !plain_dir(&record.admin) {
                return Err("Worktree metadata is unavailable; full tree retained".into());
            }
            place::belongs(&record.admin, &record.original)?;
            place::link(&tree, &record.admin)?;
            mark(&record.admin)?;
        }
        if let Some(parent) = record.original.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // The metadata first: cut short after that, it is as when putting it away stopped half way,
        // and this can be asked for again.
        let registering = plain_dir(&state);
        if registering {
            if !vacant(&record.admin) {
                return Err("Worktree registration is occupied; recovery kept".into());
            }
            place::hold(&state)?;
            std::fs::rename(&state, &record.admin).map_err(|e| e.to_string())?;
        }
        if let Err(e) = rename(&tree, &record.original) {
            if registering {
                // No registration without its tree.
                let _ = std::fs::rename(&record.admin, &state);
            }
            return Err(e.to_string());
        }
        place::release(&record.admin);
        Ok(())
    }

    /// Only called after a separate explicit confirmation. Traversal is anchored to held
    /// directory handles; mount boundaries/reparse points are refused.
    pub fn purge_recovery(
        repo: &Path,
        directory: &Path,
        check_use: impl FnOnce(&Path) -> Result<Option<String>, String>,
    ) -> Result<(), String> {
        purge_after_validation(repo, directory, || {}, check_use)
    }
}

fn purge_after_validation(
    repo: &Path,
    directory: &Path,
    after: impl FnOnce(),
    check_use: impl FnOnce(&Path) -> Result<Option<String>, String>,
) -> Result<(), String> {
    let _operation = lock::acquire(&root(repo)?, directory)?;
    let held = purge::Purge::open(&root(repo)?, directory)?;
    let record = record(repo, directory)?;
    // Put away whole, its metadata is in here: what has its name now is another worktree's.
    let halfway = !plain_dir(&directory.join("git-state"));
    eprintln!(
        "gitcraft confirmed recovery purge requested: {}",
        directory.display()
    );
    after();
    // The mandatory observer check runs after filesystem preflight, immediately before
    // destructive traversal, while restore and other purges are still excluded.
    let result = held.remove(|| {
        if let Some(reason) = check_use(directory)? {
            return Err(reason);
        }
        Ok(())
    });
    // Put away half way, git still has its metadata: with the tree gone, a prune may take it.
    if result.is_ok() && halfway && place::belongs(&record.admin, &record.original).is_ok() {
        place::release(&record.admin);
    }
    eprintln!(
        "gitcraft recovery purge result for {}: {result:?}",
        directory.display()
    );
    result
}

#[cfg(test)]
#[path = "tests/purge_tests.rs"]
mod tests;
