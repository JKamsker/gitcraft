//! The records of the hibernated worktrees: a file each in `<git-common-dir>/gitcraft/
//! hibernated`, written whole or not at all, and a ref each that keeps the commit.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::{Inspection, Target};
use crate::git;

/// The version of the files' format; a file of a later one is left alone.
const FORMAT: u32 = 1;
const MAX_FILE: u64 = 64 << 10;
const REFS: &str = "refs/gitcraft/hibernated";

/// A hibernated worktree as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    version: u32,
    pub id: String,
    pub path: PathBuf,
    /// The short name of the branch it had checked out.
    pub branch: String,
    pub head: String,
    /// When it was hibernated (seconds since the epoch).
    pub saved: i64,
    /// Ignored files and folders it held, which only the retained folder has.
    pub ignored: usize,
    pub ignored_bytes: u64,
    /// The name of its folder in recovery.
    #[serde(default)]
    pub retained: Option<String>,
}

impl Record {
    pub(super) fn new(target: &Target, found: &Inspection, now: i64) -> Self {
        let key = format!("{}\0{}\0{now}", target.path.display(), found.head);
        Self {
            version: FORMAT,
            id: format!("{:x}", md5::compute(key)),
            path: target.path.clone(),
            branch: target.branch.clone(),
            head: found.head.clone(),
            saved: now,
            ignored: found.ignored.len(),
            ignored_bytes: found.ignored_size.bytes,
            retained: None,
        }
    }
}

fn folder(repo: &Path) -> Result<PathBuf, String> {
    let out = git::run(
        Some(repo),
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Ok(PathBuf::from(out.trim())
        .join("gitcraft")
        .join("hibernated"))
}

/// An id names a file and a ref: hexadecimal digits only.
fn checked(id: &str) -> Result<&str, String> {
    let hex = !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then_some(id)
        .ok_or_else(|| crate::i18n::text("worktree-hibernate-unknown").to_owned())
}

fn file(repo: &Path, id: &str) -> Result<PathBuf, String> {
    Ok(folder(repo)?.join(format!("{}.json", checked(id)?)))
}

pub(super) fn pin(repo: &Path, record: &Record) -> Result<(), String> {
    let name = format!("{REFS}/{}", checked(&record.id)?);
    git::run(Some(repo), &["update-ref", &name, &record.head]).map(drop)
}

pub(super) fn unpin(repo: &Path, id: &str) -> Result<(), String> {
    let name = format!("{REFS}/{}", checked(id)?);
    git::run(Some(repo), &["update-ref", "-d", &name]).map(drop)
}

pub(super) fn write(repo: &Path, record: &Record) -> Result<(), String> {
    let folder = folder(repo)?;
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let mut temp = tempfile::NamedTempFile::new_in(&folder).map_err(failed)?;
    temp.write_all(&bytes).map_err(failed)?;
    temp.as_file().sync_all().map_err(failed)?;
    temp.persist(file(repo, &record.id)?)
        .map_err(|e| failed(e.error))?;
    // The rename itself, kept across a crash where the filesystem allows it.
    let _ = crate::dir_sync::sync(&folder);
    Ok(())
}

pub(super) fn read(repo: &Path, id: &str) -> Result<Record, String> {
    let unknown = || crate::i18n::text("worktree-hibernate-unknown").to_owned();
    let name = format!("{}.json", checked(id)?);
    parse(&folder(repo)?, &name).ok_or_else(unknown)
}

/// The record in `folder`'s file `name`, if it is one this version understands.
fn parse(folder: &Path, name: &str) -> Option<Record> {
    let bytes = crate::safe_read::read_inside(folder, name, MAX_FILE)?;
    let record: Record = serde_json::from_slice(&bytes).ok()?;
    let retained = (record.retained.as_deref()).is_none_or(|n| {
        n.strip_prefix("tree-")
            .is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_alphanumeric()))
    });
    let ours = record.version <= FORMAT
        && name.strip_suffix(".json") == Some(record.id.as_str())
        && record.path.is_absolute()
        && record.head.bytes().all(|b| b.is_ascii_hexdigit())
        && !record.head.is_empty()
        && retained;
    ours.then_some(record)
}

/// Every record that can be read, the latest first.
pub(super) fn read_all(repo: &Path) -> Result<Vec<Record>, String> {
    let folder = folder(repo)?;
    let entries = match std::fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", folder.display())),
    };
    let mut records: Vec<Record> = entries
        .flatten()
        .filter_map(|e| parse(&folder, e.file_name().to_str()?))
        .collect();
    records.sort_by(|a, b| (b.saved, &a.path).cmp(&(a.saved, &b.path)));
    Ok(records)
}

pub(super) fn remove(repo: &Path, id: &str) -> Result<(), String> {
    let file = file(repo, id)?;
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", file.display()))
        }
        _ => Ok(()),
    }
}
