//! Append-only recovery receipts. A receipt is durable before its destructive effect.
//! Recovery never resets a worktree: uncertain work stays discoverable in the archive.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Phase {
    Archiving,
    Archived,
    Clearing,
    Parked,
    Restoring,
    Restored,
    Cleanup,
    Dropping { branch: String },
    Uncertain,
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    version: u32,
    phase: Phase,
}

#[path = "journal/dirs.rs"]
mod dirs;
pub(super) use dirs::{sync_ancestors, sync_ancestors_of, sync_dir};

// FlushFileBuffers requires GENERIC_WRITE on Windows, including for an existing
// archive or live file. Unix permits fsync on a read-only descriptor. Never create,
// truncate, change permissions, or skip a failed flush to obtain durability.
fn sync_existing(
    path: &Path,
    windows: bool,
    flush: impl FnOnce(&std::fs::File) -> std::io::Result<()>,
) -> Result<(), String> {
    #[cfg(recovery_recording)]
    if windows && std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
        return Err(format!(
            "Windows access policy denies write-open of {}",
            path.display()
        ));
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(windows)
        .open(path)
        .map_err(|e| format!("Open recovery file {} for sync: {e}", path.display()))?;
    flush(&file).map_err(|e| format!("Sync recovery file {}: {e}", path.display()))
}

pub(super) fn sync_file(path: &Path) -> Result<(), String> {
    sync_existing(
        path,
        super::durability::windows_policy(),
        std::fs::File::sync_all,
    )?;
    super::effects::boundary("file-synced")
}

pub(super) fn sync_tree(dir: &Path) -> Result<(), String> {
    sync_subtree(dir, dir)
}

fn sync_subtree(dir: &Path, root: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            sync_subtree(&entry.path(), root)?;
        } else if kind.is_file() {
            let path = entry.path();
            let key = path.strip_prefix(root).map_err(|e| e.to_string())?;
            if !super::durability::proven(root, &key.to_string_lossy(), &path)? {
                sync_existing(
                    &path,
                    super::durability::windows_policy(),
                    std::fs::File::sync_all,
                )?;
            }
        } else {
            return Err("Recovery archive contains a non-regular file".into());
        }
    }
    sync_dir(dir)
}

#[path = "journal/receipts.rs"]
mod receipts;
pub(super) use receipts::{atomic_write, latest, record};

/// Finish only archive movement after a proven restore. Repeated calls are harmless.
/// Raw files, original index and metadata are retained even after successful restoration.
pub(super) fn retire(repo: &Path, id: &str) -> Result<(), String> {
    // `None`: already removed by a previous cleanup attempt. One that can't be (another Git, or
    // a stopped one's `packed-refs.lock`, which isn't ours to remove) is tried again by the next
    // listing: all else is done, and the archive has its own ref by now.
    if let Some(parked) = retire_pinned(repo, id)?
        && let Err(e) = super::pins::unpin(repo, &parked.ref_name(), Some(&parked.snapshot))
    {
        super::effects::note(&format!("{} not deleted: {e}", parked.ref_name()));
    }
    Ok(())
}

/// All of [`retire`] but its last step: the archive, if its original ref is still to delete.
fn retire_pinned(repo: &Path, id: &str) -> Result<Option<Parked>, String> {
    let source = folder(repo, id)?;
    let destination = crate::agent::repo_file(repo, &format!("parked-recovery/{id}"))?;
    let authoritative = super::discovery::locate(repo, id)?;
    let metadata = authoritative.join("parked.json");
    let parked: Parked =
        serde_json::from_slice(&std::fs::read(metadata).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let recovery_ref = format!("refs/gitcraft/parked-recovery/{id}");
    match run(repo, &["rev-parse", "-q", "--verify", &recovery_ref]) {
        Ok(tip) if tip.trim_end_matches(['\n', '\r']) == parked.snapshot => {
            // Written by an attempt that stopped before the move, maybe before its flush.
            if authoritative == source {
                super::pins::flush(repo, &recovery_ref)?;
            }
        }
        Ok(_) => return Err(format!("Recovery ref collision: {recovery_ref}")),
        Err(_) => super::pins::pin(repo, &recovery_ref, &parked.snapshot, &authoritative)?,
    }
    if authoritative == source {
        retire_paths(&source, &destination)?;
    } else {
        sync_ancestors(&destination)?;
        sync_dir(source.parent().ok_or("Missing source parent")?)?;
    }
    match run(repo, &["rev-parse", "-q", "--verify", &parked.ref_name()]) {
        Ok(tip) if tip.trim_end_matches(['\n', '\r']) == parked.snapshot => Ok(Some(parked)),
        Ok(_) => Err("Original parking ref moved; both archives retained".into()),
        Err(_) => Ok(None),
    }
}

pub(super) fn retire_paths(source: &Path, destination: &Path) -> Result<(), String> {
    if !source.exists() && destination.join("parked").is_dir() {
        sync_ancestors(destination)?;
        if let Some(parent) = source.parent() {
            sync_dir(parent)?;
        }
        return Ok(());
    }
    match std::fs::create_dir(destination) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            reserve(destination)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // An empty reservation can remain after interruption before rename. Never
            // merge with a nonempty archive, even when it has the same identifier.
            if std::fs::read_dir(destination)
                .map_err(|e| e.to_string())?
                .next()
                .is_some()
            {
                return Err(format!(
                    "Recovery archive collision: {}",
                    destination.display()
                ));
            }
        }
        Err(e) => return Err(e.to_string()),
    }
    if destination.join("parked").exists() {
        return Err(format!(
            "Recovery archive collision: {}",
            destination.display()
        ));
    }
    std::fs::rename(source, destination.join("parked")).map_err(|e| e.to_string())?;
    super::effects::boundary("archive-moved")?;
    sync_ancestors(destination)?;
    if let Some(parent) = destination.parent() {
        sync_dir(parent)?;
    }
    if let Some(parent) = source.parent() {
        sync_dir(parent)?;
    }
    // The caller pins snapshot objects under the recovery ref before moving the archive.
    Ok(())
}

/// [`retire`] for a listing: an archive whose snapshot Git lost, or can't read, can't be pinned,
/// so it stays where it is, still listed. It must not hide the repository's other archives.
fn retire_listed(repo: &Path, parked: &Parked) -> Result<(), String> {
    let Err(e) = retire(repo, &parked.id) else {
        return Ok(());
    };
    let recovery = format!("refs/gitcraft/parked-recovery/{}", parked.id);
    let pinned = run(repo, &["rev-parse", "-q", "--verify", &recovery]).is_ok();
    if pinned && super::pins::intact(repo, &parked.snapshot).is_ok() {
        return Err(e);
    }
    super::effects::note(&format!("{} can't be pinned: {e}", parked.id));
    Ok(())
}

/// Reconcile moved archives too; never infer live restoration from a receipt alone.
pub(super) fn recover_locked(repo: &Path, parked: &Parked) -> Result<bool, String> {
    let source = folder(repo, &parked.id)?;
    let dir = super::discovery::locate(repo, &parked.id)?;
    if dir != source {
        retire_listed(repo, parked)?;
        return Ok(true); // Retained archives remain discoverable and actionable.
    }
    super::pins::repin(repo, parked, &dir);
    match latest(&dir)? {
        Some(Phase::Restored | Phase::Cleanup) => {
            let gd = git_dir(repo)?;
            if super::restore::verified(repo, &gd, &dir, parked)? {
                super::restore::sync_live(repo, &gd, parked)?;
                record(&dir, Phase::Restored)?;
                retire_listed(repo, parked)?;
            }
            Ok(true)
        }
        _ => Ok(true),
    }
}

#[cfg(test)]
#[path = "journal/tests.rs"]
mod tests;
