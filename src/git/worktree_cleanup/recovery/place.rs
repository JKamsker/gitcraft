//! Where a retained worktree's private Git metadata was and goes back to.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::super::files::real;
use super::{Record, vacant};

/// Refuses `admin` unless Git keeps it for the worktree at `tree`: a remembered answer about
/// that path can be of a worktree that was there before.
pub(super) fn belongs(admin: &Path, tree: &Path) -> Result<(), String> {
    let back = std::fs::read_to_string(admin.join("gitdir")).map_err(|e| e.to_string())?;
    // Relative to `admin` with `worktree.useRelativePaths`.
    let back = admin.join(back.trim_end_matches(['\r', '\n']));
    // The tree is mostly elsewhere now, and its place can be spelled in more than one way.
    if real(&back) == real(&tree.join(".git")) {
        Ok(())
    } else {
        Err("Git's metadata there belongs to another worktree".into())
    }
}

/// Makes `record` name a place for the metadata that is free: Git gives the name of a
/// worktree that is gone to the next one whose folder is called alike. The tree's `.git` is
/// made to name the same place, and the metadata the tree's.
pub(super) fn register(directory: &Path, record: &mut Record) -> Result<(), String> {
    if !vacant(&record.admin) {
        // Or of a worktree at this very path, whose folder is missing.
        if belongs(&record.admin, &record.original).is_ok() {
            return Err("Worktree registration is occupied; recovery kept".into());
        }
        record.admin = free(&record.admin)?;
        let json = serde_json::to_vec(record).map_err(|e| e.to_string())?;
        replace(&directory.join("record.json"), &json)?;
    }
    link(&directory.join("tree"), &record.admin)?;
    // Relative to where the metadata was: that can have been another place.
    let back = directory.join("git-state/gitdir");
    let named = std::fs::read_to_string(&back).map_err(|e| e.to_string())?;
    if Path::new(named.trim_end_matches(['\r', '\n'])).is_absolute() {
        return Ok(());
    }
    let named = crate::git::bundle_git_path(&record.original.join(".git"))?;
    replace(&back, format!("{named}\n").as_bytes())
}

/// Makes the `.git` file of `tree` name `admin` by its whole path, unless it does already.
pub(super) fn link(tree: &Path, admin: &Path) -> Result<(), String> {
    let link = tree.join(".git");
    let is_file = std::fs::symlink_metadata(&link).is_ok_and(|m| m.is_file());
    if !is_file {
        return Err("The retained tree has no plain .git file; recovery kept".into());
    }
    let text = std::fs::read_to_string(&link).map_err(|e| e.to_string())?;
    let named = Path::new(
        text.trim_end_matches(['\r', '\n'])
            .trim_start_matches("gitdir: "),
    );
    // `admin` itself may not be there yet, the folder it goes in is.
    if named.is_absolute()
        && named.file_name() == admin.file_name()
        && let (Some(a), Some(b)) = (named.parent(), admin.parent())
        && crate::remote::same_dir(a, b)
    {
        return Ok(());
    }
    let named = crate::git::bundle_git_path(admin)?;
    replace(&link, format!("gitdir: {named}\n").as_bytes())
}

/// Why git holds on to metadata whose tree is on its way: as `git worktree lock` notes it.
const HELD: &str = "gitcraft is moving this worktree";
/// The same, as noted before worktrees on their way out were held too.
const RESTORING: &str = "gitcraft is restoring this worktree";

/// Whether `why` is what [`hold`] notes, and no lock of the user's.
pub(in super::super) fn held(why: &str) -> bool {
    matches!(why, HELD | RESTORING)
}

/// Has git keep the metadata `admin` while its tree isn't there: `git worktree prune` would
/// delete it. Whether this is what holds it: a lock can be the user's, or of another window at
/// the same worktree.
pub(super) fn hold(admin: &Path) -> Result<bool, String> {
    let locked = admin.join("locked");
    let new = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(&locked);
    let mut file = match new {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    let written = file.write_all(HELD.as_bytes());
    drop(file);
    // Half written (the disk is full), it would be taken for a lock of the user's.
    written.map(|()| true).map_err(|e| {
        let _ = std::fs::remove_file(&locked);
        e.to_string()
    })
}

/// Undoes [`hold`], also of an earlier attempt, but no lock of the user's.
pub(super) fn release(admin: &Path) {
    let locked = admin.join("locked");
    if std::fs::read_to_string(&locked).is_ok_and(|why| held(why.trim_end())) {
        let _ = std::fs::remove_file(&locked);
    }
}

fn free(admin: &Path) -> Result<PathBuf, String> {
    let name = admin.file_name().ok_or("Invalid recovery metadata")?;
    (1..1000)
        .map(|n| admin.with_file_name(format!("{}{n}", name.to_string_lossy())))
        .find(|at| vacant(at))
        .ok_or_else(|| "Worktree registration is occupied; recovery kept".into())
}

/// Writes `file` whole or not at all.
fn replace(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder = file.parent().ok_or("Invalid recovery item")?;
    let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
    temp.write_all(bytes).map_err(|e| e.to_string())?;
    temp.as_file().sync_all().map_err(|e| e.to_string())?;
    temp.persist(file)
        .map(drop)
        .map_err(|e| e.error.to_string())
}
