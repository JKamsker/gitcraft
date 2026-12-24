//! The external tools open now: what waits for them, and what must not go on meanwhile.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The repositories a diff or merge tool is open on, once for each tool.
static OPEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// A tool in [`OPEN`], taken out again when this is dropped.
pub(super) struct Open(PathBuf);

impl Open {
    pub(super) fn new(repo: &Path) -> Self {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        open.push(repo.to_path_buf());
        Self(repo.to_path_buf())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = open.iter().position(|repo| *repo == self.0) {
            open.swap_remove(i);
        }
    }
}

/// Whether a diff or merge tool is open on `repo`, for as long as the user likes: its tab is
/// not suspended, which would close the tool.
pub(in crate::repo) fn is_open(repo: &Path) -> bool {
    OPEN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|open| open == repo)
}

/// The conflicted files a merge tool is open on, by repository: a second one on the same file
/// would write over what the first saves.
static MERGING: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

/// A file in [`MERGING`], taken out again when this is dropped (however the work holding it
/// ends, a panic included).
pub(super) struct Merging {
    entry: (PathBuf, String),
    _open: Open,
}

impl Merging {
    /// Marks `path` of `repo` as open in a merge tool, unless it already is.
    pub(super) fn register(repo: &Path, path: &str) -> Option<Merging> {
        let entry = (repo.to_path_buf(), path.to_owned());
        let mut open = MERGING.lock().unwrap_or_else(|e| e.into_inner());
        if open.contains(&entry) {
            return None;
        }
        open.push(entry.clone());
        Some(Merging {
            entry,
            _open: Open::new(repo),
        })
    }

    /// The conflicted file.
    pub(super) fn path(&self) -> &str {
        &self.entry.1
    }
}

impl Drop for Merging {
    fn drop(&mut self) {
        let mut open = MERGING.lock().unwrap_or_else(|e| e.into_inner());
        open.retain(|e| *e != self.entry);
    }
}

/// Whether a merge tool is open on `path` of `repo`: the conflict editor of the file waits.
pub(crate) fn is_merging(repo: &Path, path: &str) -> bool {
    MERGING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|(r, p)| r == repo && p == path)
}

/// The files a merge tool is open on now (for tests).
#[cfg(all(test, unix))]
pub(in crate::repo) fn merging() -> Vec<(PathBuf, String)> {
    MERGING.lock().map(|open| open.clone()).unwrap_or_default()
}

/// A tool open on `repo` until this is dropped.
#[cfg(test)]
pub(in crate::repo) fn open_for_tests(repo: &Path) -> impl Drop + use<> {
    Open::new(repo)
}
