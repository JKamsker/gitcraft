//! The task contexts' files: one per branch in `<git-common-dir>/gitcraft/tasks`, named after a
//! hash of the branch's full ref name, so every worktree of the repository finds the same one.
//! Each is written whole to a temporary file beside it and renamed over the old one, as the
//! drafts are, so a crash mid-write leaves the previous version; a file that can't be read, or
//! that a newer gitcraft wrote, is reported as such and never taken for an empty context.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git;

/// The version of the files' format. A file of a later version is not read (nor overwritten
/// without the user saving over it).
pub(super) const FORMAT: u32 = 1;
/// The largest file read; a context is a few lines of text.
const MAX_FILE: u64 = 256 * 1024;
/// The largest one written: a context may grow a little when it moves to a longer name.
const MAX_SAVED: usize = MAX_FILE as usize - 16 * 1024;
/// At most this many files are looked at for the switcher's list.
const MAX_LISTED: usize = 500;
/// At most this many pins and commands are kept.
pub(super) const MAX_ITEMS: usize = 100;

/// What is kept about a branch's investigation, as the user wrote it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Task {
    /// The next step, in the user's words.
    #[serde(default)]
    pub next_step: String,
    /// Commands that reproduce the problem or run its tests, one per entry.
    #[serde(default)]
    pub commands: Vec<String>,
    /// Paths (relative to the repository's root, `/` between names) to come back to.
    #[serde(default)]
    pub pins: Vec<String>,
    /// Commit ranges to come back to. A gitcraft from before them reads the rest, and drops
    /// them when it writes the context.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<super::ranges::Range>,
    /// A link to the issue or discussion, if any.
    #[serde(default)]
    pub issue: String,
}

impl Task {
    pub fn is_empty(&self) -> bool {
        self.next_step.trim().is_empty()
            && self.commands.is_empty()
            && self.pins.is_empty()
            && self.ranges.is_empty()
            && self.issue.trim().is_empty()
    }
}

/// A saved context, with what it was saved against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    pub version: u32,
    /// The branch's full ref name (`refs/heads/…`).
    pub refname: String,
    /// The commit the branch was at when it was saved; none for a branch without commits.
    pub tip: Option<String>,
    /// When it was saved (seconds since the epoch).
    pub saved: i64,
    /// Since when the branch is known by this name, if it was renamed since it was saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed: Option<i64>,
    /// The worktree it was saved in.
    #[serde(default)]
    pub worktree: String,
    #[serde(flatten)]
    pub task: Task,
}

impl Saved {
    /// Whether `other` is this save, perhaps moved to another branch name in between.
    pub fn is_same_save(&self, other: &Saved) -> bool {
        let at = |saved: &Saved| Saved {
            refname: String::new(),
            renamed: None,
            ..saved.clone()
        };
        at(self) == at(other)
    }
}

/// Why a saved context can't be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    /// The file isn't a context of this branch (damaged, cut short, too large).
    Damaged(String),
    /// A later gitcraft wrote it, in format `0`.
    Newer(u32),
}

/// Where the contexts of the repository (or worktree) at `repo` are kept.
pub(super) fn folder(repo: &Path) -> Result<PathBuf, String> {
    let out = git::run(
        Some(repo),
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    let common = out.trim();
    if common.is_empty() {
        return Err("git did not say where the repository's data is".into());
    }
    Ok(PathBuf::from(common).join("gitcraft").join("tasks"))
}

/// The file of `refname`'s context in `folder`.
pub(super) fn file_of(folder: &Path, refname: &str) -> PathBuf {
    folder.join(format!("{:x}.json", md5::compute(refname.as_bytes())))
}

/// `refname`'s context in `folder`: none when there is none, the problem when there is one that
/// can't be read.
pub(super) fn load(folder: &Path, refname: &str) -> Result<Option<Saved>, Problem> {
    let file = file_of(folder, refname);
    let bytes = match read_bounded(&file) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(None),
        Err(why) => return Err(Problem::Damaged(why)),
    };
    parse(&bytes, refname).map(Some)
}

/// `bytes` read as `refname`'s context.
pub(super) fn parse(bytes: &[u8], refname: &str) -> Result<Saved, Problem> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let damaged = |e: serde_json::Error| Problem::Damaged(e.to_string());
    let version: Version = serde_json::from_slice(bytes).map_err(damaged)?;
    if version.version > FORMAT {
        return Err(Problem::Newer(version.version));
    }
    let saved: Saved = serde_json::from_slice(bytes).map_err(damaged)?;
    if saved.refname != refname {
        return Err(Problem::Damaged(format!(
            "it belongs to {}, not {refname}",
            saved.refname
        )));
    }
    Ok(saved)
}

/// Saves `task` as `refname`'s context, the branch being at `tip`; an empty task removes it.
pub(super) fn save(
    folder: &Path,
    refname: &str,
    tip: Option<String>,
    worktree: &Path,
    task: Task,
    now: i64,
) -> Result<Option<Saved>, String> {
    if task.is_empty() {
        delete(folder, refname)?;
        return Ok(None);
    }
    let saved = Saved {
        version: FORMAT,
        refname: refname.to_owned(),
        tip,
        saved: now,
        renamed: None,
        worktree: worktree.display().to_string(),
        task,
    };
    let bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_SAVED {
        let args = [("limit", (MAX_SAVED / 1024).into())];
        return Err(crate::i18n::message("task-context-too-large", &args));
    }
    write_whole(&file_of(folder, refname), &bytes)?;
    Ok(Some(saved))
}

/// Writes `bytes` to `file` whole or not at all: to a new temporary file beside it, flushed,
/// then renamed over it. (The drafts' own helper is in the settings domain, which a feature
/// may not reach.)
fn write_whole(file: &Path, bytes: &[u8]) -> Result<(), String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut name = file.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}-{n}.tmp", std::process::id()));
    let temp = folder.join(name);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, file));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("{}: {e}", file.display()));
    }
    // The rename itself, kept across a crash where the filesystem allows it.
    let _ = crate::dir_sync::sync(folder);
    Ok(())
}

/// Removes `refname`'s context; none is fine.
pub(super) fn delete(folder: &Path, refname: &str) -> Result<(), String> {
    let file = file_of(folder, refname);
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", file.display()))
        }
        _ => Ok(()),
    }
}

/// The next step of every readable context in `folder`, by the branch's ref name: what the
/// worktree switcher shows.
pub(super) fn list(folder: &Path) -> BTreeMap<String, String> {
    let found = all(folder, MAX_LISTED).unwrap_or_default().0;
    (found.into_iter())
        .map(|saved| (saved.refname, saved.task.next_step))
        .collect()
}

/// Every readable context among the first `most` files of `folder`, and how many files there
/// can't be read (damaged, foreign, or written by a newer gitcraft).
pub(super) fn all(folder: &Path, most: usize) -> Result<(Vec<Saved>, usize), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(failed(e)),
    };
    let (mut found, mut unreadable) = (Vec::new(), 0);
    for entry in entries.take(most) {
        let path = entry.map_err(failed)?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        match read_any(folder, &path) {
            Some(saved) => found.push(saved),
            None => unreadable += 1,
        }
    }
    Ok((found, unreadable))
}

/// The context in the file `path` of `folder`, whichever branch it is of.
fn read_any(folder: &Path, path: &Path) -> Option<Saved> {
    #[derive(Deserialize)]
    struct Head {
        refname: String,
    }
    let bytes = read_bounded(path).ok()??;
    let head = serde_json::from_slice::<Head>(&bytes).ok()?;
    // Only the file this branch would be kept in: a copy under another name is not it.
    if file_of(folder, &head.refname) != path {
        return None;
    }
    parse(&bytes, &head.refname).ok()
}

/// Makes `saved` the context of `to` instead, which is known by that name since `at`, otherwise as it
/// was saved. None, with nothing changed, when `to` has a context of its own (even one that
/// can't be read). The contexts are to be held.
pub(super) fn rename(
    folder: &Path,
    saved: &Saved,
    to: &str,
    at: i64,
) -> Result<Option<Saved>, String> {
    let moved = Saved {
        refname: to.to_owned(),
        renamed: Some(at),
        ..saved.clone()
    };
    match load(folder, to) {
        Ok(None) => {
            let bytes = serde_json::to_vec_pretty(&moved).map_err(|e| e.to_string())?;
            if bytes.len() as u64 > MAX_FILE {
                return Ok(None);
            }
            write_whole(&file_of(folder, to), &bytes)?;
        }
        // Written by a move that was interrupted before it removed the old file.
        Ok(Some(there)) if there == moved => {}
        _ => return Ok(None),
    }
    delete(folder, &saved.refname)?;
    Ok(Some(moved))
}

/// The contents of `file`, none when it isn't there; too large a file, or one that isn't a
/// plain file, is an error.
fn read_bounded(file: &Path) -> Result<Option<Vec<u8>>, String> {
    let handle = match std::fs::File::open(file) {
        Ok(handle) => handle,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let meta = handle.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a file".into());
    }
    let mut bytes = Vec::new();
    handle
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("too large".into());
    }
    Ok(Some(bytes))
}

/// `path` as a pin: relative to the root, `/` between names, nothing that leaves the
/// repository; none when it isn't one.
pub(super) fn pin(path: &str) -> Option<String> {
    let path = path.trim().replace('\\', "/");
    let names: Vec<&str> = path
        .split('/')
        .filter(|n| !n.is_empty() && *n != ".")
        .collect();
    let bad = |n: &&str| *n == ".." || n.chars().any(char::is_control);
    if names.is_empty() || names.iter().any(bad) || path.starts_with('/') || names[0].contains(':')
    {
        return None;
    }
    Some(names.join("/"))
}
