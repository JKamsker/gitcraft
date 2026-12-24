//! Where a retained worktree's private Git metadata was and goes back to.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{Record, vacant};

/// Refuses `admin` unless Git keeps it for the worktree at `tree`: a remembered answer about
/// that path can be of a worktree that was there before.
pub(super) fn belongs(admin: &Path, tree: &Path) -> Result<(), String> {
    let back = std::fs::read_to_string(admin.join("gitdir")).map_err(|e| e.to_string())?;
    // Relative to `admin` with `worktree.useRelativePaths`.
    let back = admin.join(back.trim_end_matches(['\r', '\n']));
    if crate::remote::same_dir(&back, &tree.join(".git")) {
        Ok(())
    } else {
        Err("Git's metadata there belongs to another worktree".into())
    }
}

/// Makes `record` name a place for the metadata that is free: Git gives the name of a
/// worktree that is gone to the next one whose folder is called alike. The tree's `.git` is
/// made to name the same place.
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
    let link = directory.join("tree").join(".git");
    let is_file = std::fs::symlink_metadata(&link).is_ok_and(|m| m.is_file());
    if !is_file {
        return Err("The retained tree has no plain .git file; recovery kept".into());
    }
    let text = std::fs::read_to_string(&link).map_err(|e| e.to_string())?;
    let line = text.trim_end_matches(['\r', '\n']);
    let (parent, name) = line
        .rsplit_once('/')
        .ok_or("The retained tree's .git file names no worktree; recovery kept")?;
    let wanted = (record.admin.file_name()).ok_or("Invalid recovery metadata")?;
    let wanted = wanted.to_string_lossy();
    if name == wanted {
        return Ok(());
    }
    replace(&link, format!("{parent}/{wanted}\n").as_bytes())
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
