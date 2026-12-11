//! Forgetting a put-aside: its folder and its ref removed, safe at every crash point (gap G5
//! of `DURABILITY-AUDIT.md`). A recursive delete of `parked/<id>` stopped halfway could leave
//! `parked.json` without `journal-v1/`, which read as a parked merge. So the folder is first
//! renamed aside, out of discovery's sight, in one step:
//!
//! 1. `parked/<id>` → `parked/.forgetting-<id>` (the tombstone), then `parked/` is flushed.
//!    A stop before the flush leaves the folder at either name, whole, and the ref.
//! 2. The ref `refs/gitcraft/parked/<id>` is deleted. A stop before it leaves a ref with no
//!    folder; the tombstone says it is to go.
//! 3. The tombstone is removed, its journal first. A stop leaves part of a tombstone.
//!
//! Discovery never reads a tombstone. [`sweep`], on every listing, finishes each one found:
//! step 2 again, then step 3. The rename comes before the ref deletion so that the folder,
//! which discovery reads, never outlives the ref: a ref left without a folder is never
//! listed and is deleted by the sweep, while a folder left without its ref would be listed
//! with nothing keeping its snapshot from Git's garbage collection.
use super::*;

/// The prefix of a tombstone's name in `parked/`. No id may start with it
/// ([`locking::acquire`] refuses one).
pub(super) const TOMBSTONE: &str = ".forgetting-";

/// Whether `name`, an entry of `parked/`, is a tombstone rather than an archive.
pub(super) fn is_tombstone(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(TOMBSTONE.as_bytes())
}

fn tombstone(repo: &Path, id: &str) -> Result<PathBuf, String> {
    crate::agent::repo_file(repo, &format!("parked/{TOMBSTONE}{id}"))
}

/// Removes `id`'s folder and ref, in the order above. The caller holds `id`'s lease. An
/// error before the rename leaves both as they were; after it, the next listing finishes.
pub(super) fn forget_locked(repo: &Path, id: &str) -> Result<(), String> {
    let dir = folder(repo, id)?;
    let tomb = tombstone(repo, id)?;
    // One left by an earlier forget of this id goes first: the rename never lands on it.
    remove(&tomb)?;
    match rename_aside(&dir, &tomb) {
        Ok(()) => {
            effects::boundary("forget-tombstoned")?;
            journal::sync_dir(tomb.parent().ok_or("Missing archive parent")?)?;
            effects::boundary("forget-tombstone-durable")?;
        }
        // No folder (never made, or forgotten already): only a ref can be left.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(format!(
                "couldn't move {} aside to forget it: {e}",
                dir.display()
            ));
        }
    }
    finish(repo, id, &tomb)
}

/// Steps 2 and 3 for `tomb`, under `id`'s lease. Repeating them is harmless.
fn finish(repo: &Path, id: &str, tomb: &Path) -> Result<(), String> {
    // A reservation made again under this id owns the ref now: it is left alone.
    if !folder(repo, id)?.exists() {
        run(repo, &["update-ref", "-d", &format!("{REF_PREFIX}{id}")])?;
    }
    // The journal first: the state a recursive delete of the folder itself could have left.
    // As a tombstone it is never read, so a stop here is a stop like any other.
    remove(&tomb.join("journal-v1"))?;
    effects::boundary("forget-journal-removed")?;
    remove(tomb)?;
    effects::boundary("forget-removed")
}

fn remove(dir: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("couldn't remove {}: {e}", dir.display()))
        }
        _ => Ok(()),
    }
}

/// On Windows a file in `dir` that another process (an indexer or a virus scanner reading
/// what was just written) holds without delete sharing refuses the rename for a moment:
/// tried 5 times, pausing 20, 40, 60 and 80 ms, like a held directory's flush.
fn rename_aside(dir: &Path, tomb: &Path) -> std::io::Result<()> {
    let mut pause = 20;
    loop {
        match std::fs::rename(dir, tomb) {
            Err(e)
                if cfg!(windows)
                    && pause <= 80
                    && e.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                std::thread::sleep(std::time::Duration::from_millis(pause));
                pause += 20;
            }
            done => return done,
        }
    }
}

/// Finishes every forget a crash stopped (each tombstone in `parked/`), each under its id's
/// lease. One that fails or is busy stays for the next listing, noted: a tombstone is never
/// listed, so nothing else waits on it.
pub(super) fn sweep(repo: &Path) {
    let Ok(Ok(entries)) = crate::agent::repo_file(repo, "parked").map(std::fs::read_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_prefix(TOMBSTONE)) else {
            continue;
        };
        let finished = locking::acquire(repo, id).and_then(|_lease| {
            // Another listing may have finished it before the lease was taken: harmless.
            finish(repo, id, &entry.path())
        });
        if let Err(e) = finished {
            effects::note(&format!(
                "forget of {id} not finished ({}): {e}",
                entry.path().display()
            ));
        }
    }
}
