//! The records of the hibernated worktrees: a file each in `<git-common-dir>/gitcraft/
//! hibernated`, written whole or not at all, and a ref each that keeps the commit.

use std::collections::{BTreeSet, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::super::{Inspection, Target};
use crate::git;

/// The version of the files' format; a file of a later one is left alone.
const FORMAT: u32 = 1;
const MAX_FILE: u64 = 64 << 10;
const REFS: &str = "refs/gitcraft/hibernated";
/// Of the commits only the worktree itself knew.
const OWN: &str = "refs/gitcraft/hibernated-own";
/// The most parents of one commit that keeps others: they are arguments of one command.
const PARENTS: usize = 200;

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
    /// Ignored folders that are repositories of their own: their commits may be nowhere else.
    #[serde(default)]
    pub repositories: Vec<String>,
    /// The name of its folder in recovery.
    #[serde(default)]
    pub retained: Option<String>,
    /// That folder was deleted, or begun to be: what is left of it is no longer the worktree.
    #[serde(default)]
    pub purged: bool,
}

impl Record {
    pub(super) fn new(target: &Target, found: &Inspection, now: i64) -> Self {
        // Another of the same worktree, begun in another window, is a record of its own.
        static MADE: AtomicU64 = AtomicU64::new(0);
        let key = format!(
            "{}\0{}\0{now}\0{}\0{}\0{:?}",
            target.path.display(),
            found.head,
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
        );
        Self {
            version: FORMAT,
            id: format!("{:x}", md5::compute(key)),
            path: target.path.clone(),
            branch: target.branch.clone(),
            head: found.head.clone(),
            saved: now,
            ignored: found.ignored.len(),
            ignored_bytes: found.ignored_size.bytes,
            repositories: Vec::new(),
            retained: None,
            purged: false,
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

/// Keeps the commits that only the worktree's own reflog and refs lead to (made on a detached
/// HEAD, or before an amend): put away, git doesn't look there when it deletes what nothing
/// needs. One commit with all of them as its parents does. Those another branch or hibernated
/// worktree has are kept too: these can go first. What was kept for `id` before stays kept. A ref
/// of its own to anything but a commit is refused: no commit could keep a tag for it. `tree` is
/// where the worktree is now, `id` the record's and `head` its commit.
pub(in super::super) fn pin_own(
    repo: &Path,
    tree: &Path,
    id: &str,
    head: &str,
) -> Result<(), String> {
    let here = Some(tree);
    let format = "--format=%(objecttype) %(objectname)";
    let refs = git::run(here, &["for-each-ref", format, "refs/worktree"])?;
    if refs.lines().any(|line| !line.starts_with("commit ")) {
        return Err(crate::i18n::text("worktree-hibernate-own-refs").into());
    }
    let name = format!("{OWN}/{}", checked(id)?);
    let verify = ["rev-parse", "--verify", "--quiet", &name];
    let before = git::run_ok_codes(Some(repo), &verify, &[0, 1])?;
    let before = before.trim();
    let quiet = "log.showSignature=false";
    let log = ["-c", quiet, "reflog", "show", "--format=commit %H", "HEAD"];
    let log = git::run(here, &log)?;
    // That shows only where each entry led to; the oldest one also says where it came from.
    let file = super::super::unseen::git_dir(tree)?.join("logs/HEAD");
    let entries = match std::fs::read(&file) {
        Ok(entries) => String::from_utf8_lossy(&entries).into_owned(),
        // Kept in a reftable: only this names both ends of its entries, and those of every
        // branch's reflog with them.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let all = ["rev-list", "--no-walk", "--reflog", "--single-worktree"];
            git::run(here, &all)?
        }
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let left = (entries.lines()).filter_map(|line| line.split(' ').next());
    let ids: BTreeSet<&str> = (refs.lines().chain(log.lines()))
        .filter_map(|line| line.strip_prefix("commit "))
        .chain(left)
        .chain([before])
        .filter(|id| id.bytes().any(|b| b != b'0') && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .collect();
    let ids: Vec<&str> = ids.into_iter().collect();
    let args = [
        "rev-list",
        "--ignore-missing",
        "--parents",
        "--not",
        head,
        "--not",
        "--stdin",
    ];
    let loose = git::run_input(Some(repo), &args, &format!("{}\n", ids.join("\n")))?;
    let lines: Vec<Vec<&str>> = (loose.lines())
        .map(|line| line.split(' ').collect())
        .collect();
    let parents: HashSet<&str> = (lines.iter().flat_map(|l| l.iter().skip(1)))
        .copied()
        .collect();
    let tips: Vec<&str> = (lines.iter().filter_map(|l| l.first().copied()))
        .filter(|id| !parents.contains(id))
        .collect();
    // Nothing new.
    if tips == [before] {
        return Ok(());
    }
    let tree = format!("{head}^{{tree}}");
    let mut keeper: Option<String> = None;
    for tips in tips.chunks(PARENTS) {
        let mut args = vec!["commit-tree", &tree, "-m", "Kept by gitcraft"];
        for parent in tips.iter().copied().chain(keeper.as_deref()) {
            args.extend(["-p", parent]);
        }
        let env = [
            ("GIT_AUTHOR_NAME", "gitcraft"),
            ("GIT_AUTHOR_EMAIL", "gitcraft@localhost"),
            ("GIT_COMMITTER_NAME", "gitcraft"),
            ("GIT_COMMITTER_EMAIL", "gitcraft@localhost"),
        ];
        keeper = Some(git::run_env(Some(repo), &args, &env)?.trim().to_owned());
    }
    let Some(keeper) = keeper else {
        return Ok(());
    };
    git::run(Some(repo), &["update-ref", &name, &keeper]).map(drop)
}

pub(super) fn unpin(repo: &Path, id: &str) -> Result<(), String> {
    for refs in [REFS, OWN] {
        let name = format!("{refs}/{}", checked(id)?);
        git::run(Some(repo), &["update-ref", "-d", &name])?;
    }
    Ok(())
}

pub(super) fn write(repo: &Path, record: &Record) -> Result<(), String> {
    let folder = folder(repo)?;
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(crate::i18n::text("worktree-hibernate-too-big").into());
    }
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
    let record = parse(&folder(repo)?, &name).ok_or_else(unknown)?;
    Ok(with_folder(repo, record))
}

/// `record` with the folder that was put away for it, though that was cut short before it could
/// be noted.
fn with_folder(repo: &Path, mut record: Record) -> Record {
    if record.retained.is_none() && !record.purged {
        record.retained = super::super::recovery::of_hibernated(repo, &record.id);
    }
    record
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
        .map(|record| with_folder(repo, record))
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
