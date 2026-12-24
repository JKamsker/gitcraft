//! Keeping a folder's timeline on disk, in gitcraft's own data folder (not in the repository:
//! nothing to commit by mistake, and the same for a repository elsewhere, in WSL or over SSH).
//! One JSON file per folder, written whole to a file beside it and moved over it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::{Entry, RefState, Timeline};

/// The format of the file; a newer one than this is not read (nor written over).
const VERSION: u32 = 1;

/// A timeline as kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Saved {
    pub(crate) version: u32,
    /// The folder it is for, as the tab names it (for whoever reads the file).
    #[serde(default)]
    pub(crate) folder: String,
    pub(crate) entries: Vec<Entry>,
    pub(crate) current: Option<u64>,
    pub(crate) seen: Option<RefState>,
    pub(crate) next_id: u64,
    #[serde(default)]
    pub(crate) root_redo: Option<u64>,
}

impl Saved {
    pub(crate) fn of(timeline: &Timeline, folder: &Path) -> Self {
        Self {
            version: VERSION,
            folder: folder.display().to_string(),
            entries: timeline.entries.clone(),
            current: timeline.current,
            seen: timeline.seen.clone(),
            next_id: timeline.next_id,
            root_redo: timeline.root_redo,
        }
    }
}

/// Where the timelines are kept.
fn root() -> Option<PathBuf> {
    #[cfg(test)]
    {
        Some(std::env::temp_dir().join(format!("gitcraft-timelines-{}", std::process::id())))
    }
    #[cfg(not(test))]
    {
        eframe::storage_dir("gitcraft").map(|d| d.join("timeline"))
    }
}

/// A short name for `folder` that is the same every time: its file, and the part of the
/// names of its kept refs that tells it from another worktree's (see `snapshot`).
pub(crate) fn key(folder: &Path) -> String {
    let digest = md5::compute(folder.to_string_lossy().as_bytes());
    format!("{digest:x}")[..16].to_owned()
}

pub(crate) fn file(folder: &Path) -> Option<PathBuf> {
    root().map(|r| r.join(format!("{}.json", key(folder))))
}

/// What was kept for `folder`: nothing when there is no file yet. A file that can't be read
/// (written by a newer gitcraft, or damaged) is an error, and is not written over.
pub(crate) fn load(folder: &Path) -> Result<Saved, String> {
    let Some(path) = file(folder) else {
        return Ok(Saved::default());
    };
    if let Some((_, saved)) = asked().get(&path) {
        return Ok(saved.clone());
    }
    load_from(&path)
}

/// What the file of `folder` holds, whatever is still asked to be written.
#[cfg(test)]
pub(super) fn on_disk(folder: &Path) -> Result<Saved, String> {
    load_from(&file(folder).unwrap_or_default())
}

pub(crate) fn load_from(path: &Path) -> Result<Saved, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Saved::default()),
        Err(e) => {
            return Err(crate::i18n::message(
                "repo-workflows-timeline-load-from-7d803910",
                &[
                    ("path-display-1", (path.display()).to_string().into()),
                    ("e", (e).to_string().into()),
                ],
            ));
        }
    };
    let saved: Saved = serde_json::from_str(&text).map_err(|e| {
        crate::i18n::message(
            "repo-workflows-timeline-load-from-199a3034",
            &[
                ("path-display-1", (path.display()).to_string().into()),
                ("e", (e).to_string().into()),
            ],
        )
    })?;
    if saved.version > VERSION {
        return Err(crate::i18n::message(
            "repo-workflows-timeline-load-from-ac62d083",
            &[("path-display-1", (path.display()).to_string().into())],
        ));
    }
    Ok(saved)
}

/// Numbers the writes asked for, of every tab: a tab opened again on the same folder writes
/// after the one closed.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The number of a write asked for now.
pub(super) fn next_generation() -> u64 {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

/// The newest write done of each file: an older one that runs late is skipped.
static WRITTEN: Mutex<Option<HashMap<PathBuf, u64>>> = Mutex::new(None);

/// The newest timeline asked to be written for each file, until it is on disk. A tab closing
/// leaves its last write behind: one opened on the folder before that is done reads it here,
/// or it would take what the closed one did for changes made elsewhere.
static ASKED: Mutex<BTreeMap<PathBuf, (u64, Saved)>> = Mutex::new(BTreeMap::new());

fn asked() -> std::sync::MutexGuard<'static, BTreeMap<PathBuf, (u64, Saved)>> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Asks for `saved` to be written for `folder`: the file [`write_asked`] writes.
pub(super) fn ask(folder: &Path, saved: Saved) -> Option<PathBuf> {
    let path = file(folder)?;
    asked().insert(path.clone(), (next_generation(), saved));
    Some(path)
}

/// Writes what was last asked for `path`, unless it is written already. Meant for a
/// background thread.
pub(super) fn write_asked(path: &Path) -> Result<(), String> {
    let Some((generation, saved)) = asked().get(path).cloned() else {
        return Ok(());
    };
    // Kept after a failure: it is still newer than the file, and quitting tries once more.
    save_to(path, &saved, generation)?;
    written(path, generation);
    Ok(())
}

/// Write `generation` of `path` is on disk: nothing is asked for any more, unless a newer one
/// was meanwhile.
pub(super) fn written(path: &Path, generation: u64) {
    let mut asked = asked();
    if asked
        .get(path)
        .is_some_and(|(newest, _)| *newest == generation)
    {
        asked.remove(path);
    }
}

/// Whether a write of `path` is asked for and not done.
#[cfg(test)]
pub(super) fn is_asked(path: &Path) -> bool {
    asked().contains_key(path)
}

/// Writes everything asked for and not written: gitcraft is quitting. A worker still writing one
/// of them is waited for by [`save_to`].
pub(super) fn write_all_asked() {
    let paths: Vec<PathBuf> = asked().keys().cloned().collect();
    for path in paths {
        // No window is left to say it in.
        if let Err(e) = write_asked(&path) {
            eprintln!("gitcraft: {e}");
        }
    }
}

pub(crate) fn save_to(path: &Path, saved: &Saved, generation: u64) -> Result<(), String> {
    // One write at a time: two threads moving their files over the same one could leave the
    // older last.
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    let map = written.get_or_insert_with(HashMap::new);
    if map.get(path).is_some_and(|g| *g > generation) {
        return Ok(());
    }
    let fail = |e: std::io::Error| {
        crate::i18n::message(
            "repo-workflows-timeline-save-to-a23306bd",
            &[
                ("path-display-1", (path.display()).to_string().into()),
                ("e", (e).to_string().into()),
            ],
        )
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let text = serde_json::to_string(saved).map_err(|e| {
        crate::i18n::message(
            "repo-workflows-timeline-save-to-8a68e68f",
            &[("e", (e).to_string().into())],
        )
    })?;
    // Its own part file: another gitcraft writing the same timeline can't interleave with it.
    let part = path.with_extension(format!("json.{}.part", std::process::id()));
    std::fs::write(&part, text).map_err(fail)?;
    std::fs::rename(&part, path).map_err(fail)?;
    map.insert(path.to_owned(), generation);
    Ok(())
}
