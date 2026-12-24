//! The ledger's file: `gitcraft/patch-ledger.json` in the repository's common git folder, so
//! every worktree finds the same one, on the repository's machine. It is written whole beside
//! the old one and renamed over it, under a lock file every gitcraft heeds, and only while the
//! file is still as it was read: another window's or program's change is never overwritten.
//! Nor is one made to an entry while its form was open ([`Change::Put`]). A file that can't be read, or that a later
//! gitcraft wrote, is an error, never taken for an empty ledger.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::whole;
use crate::{git, remote};

/// The version of the file's format.
const FORMAT: u32 = 1;
/// The largest file read; a ledger is a few lines of text for each patch.
const MAX_FILE: usize = 8 * 1024 * 1024;
/// No entry has a greater number, nor 0, which is one not added yet.
const MAX_ID: u64 = u32::MAX as u64;

/// Where the user says a patch stands. What Git finds never changes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Carried, upstream not asked.
    #[default]
    Carried,
    /// Offered upstream.
    Proposed,
    /// Upstream has it.
    Upstreamed,
    /// No longer wanted.
    Retired,
}

impl Status {
    pub const ALL: [Status; 4] = [
        Status::Carried,
        Status::Proposed,
        Status::Upstreamed,
        Status::Retired,
    ];

    /// Whether the fork means to have it still.
    pub fn open(self) -> bool {
        matches!(self, Status::Carried | Status::Proposed)
    }
}

/// A patch the fork carries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Why the fork has it.
    pub purpose: String,
    /// The commit that makes the change (its full hash).
    pub commit: String,
    /// The upstream issue or pull request.
    #[serde(default)]
    pub link: String,
    /// The test that fails without it.
    #[serde(default)]
    pub test: String,
    #[serde(default)]
    pub status: Status,
    /// When it was written down (seconds since the epoch).
    #[serde(default)]
    pub added: i64,
}

/// What the file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    /// Upstream's branch, as a full ref; none: guessed.
    #[serde(default)]
    pub upstream: Option<String>,
    /// The fork's branch that carries the patches, as a full ref; none: the one checked out.
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// The highest id given so far: that of an entry taken out isn't given again.
    #[serde(default)]
    pub last_id: u64,
}

impl Ledger {
    /// `entry` in place of the one with its id, or added with one of its own when that is 0.
    pub(super) fn put(&mut self, mut entry: Entry) {
        if entry.id == 0 {
            let highest = self.entries.iter().map(|e| e.id).max();
            self.last_id = self.last_id.max(highest.unwrap_or(0)) + 1;
            entry.id = self.last_id;
            self.entries.push(entry);
        } else if let Some(old) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *old = entry;
        }
    }
}

/// A change the user makes to the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The entry written anew, or added when its id is 0. `was`: what the ledger said when its
    /// form was opened; when that isn't what it says now, nothing is saved.
    Put {
        entry: Box<Entry>,
        was: Box<Entry>,
    },
    /// The entry with this id taken out.
    Remove(u64),
    /// The entry with this id, about the commit `was`, is about this one now.
    Follow {
        id: u64,
        was: String,
        commit: String,
    },
    Upstream(Option<String>),
    Branch(Option<String>),
}

/// The ledger as it was read, with what its file held then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loaded {
    pub ledger: Ledger,
    file: PathBuf,
    raw: Option<Vec<u8>>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    #[serde(flatten)]
    ledger: Ledger,
}

fn file_of(repo: &Path) -> Result<PathBuf, String> {
    const ABSOLUTE: &str = "--path-format=absolute";
    let ask = ["rev-parse", ABSOLUTE, "--git-common-dir"];
    let out = git::run(Some(repo), &ask)?;
    let common = out.trim_end_matches(['\n', '\r']);
    // A Git that doesn't know the option prints it, then the folder seen from the repository.
    let common = common.strip_prefix(ABSOLUTE).unwrap_or(common);
    let common = common.trim_start_matches(['\n', '\r']);
    if common.is_empty() {
        return Err(crate::i18n::text("patch-ledger-error-folder").to_owned());
    }
    let folder = remote::resolve(repo, common);
    Ok(remote::join(&folder, "gitcraft/patch-ledger.json"))
}

/// The ledger of the repository at `repo`: an empty one when there is no file yet.
pub fn load(repo: &Path) -> Result<Loaded, String> {
    let file = file_of(repo)?;
    let raw = whole::read(&file)?;
    let ledger = match &raw {
        None => Ledger::default(),
        Some(bytes) => parse(bytes).map_err(|why| {
            let file = file.display().to_string();
            crate::i18n::message(
                "patch-ledger-error-unreadable",
                &[("file", file.into()), ("why", why.into())],
            )
        })?,
    };
    Ok(Loaded { ledger, file, raw })
}

fn parse(bytes: &[u8]) -> Result<Ledger, String> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    if bytes.len() > MAX_FILE {
        return Err(crate::i18n::text("patch-ledger-error-large").to_owned());
    }
    let head: Version = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if head.version > FORMAT {
        return Err(crate::i18n::text("patch-ledger-error-newer").to_owned());
    }
    let saved: Saved = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    // Written by hand, or merged: which entry a change is about must be plain.
    let ids: BTreeSet<u64> = saved.ledger.entries.iter().map(|e| e.id).collect();
    let numbers = 1..=MAX_ID;
    if ids.len() < saved.ledger.entries.len()
        || !ids
            .iter()
            .chain([&saved.ledger.last_id.max(1)])
            .all(|id| numbers.contains(id))
    {
        return Err(crate::i18n::text("patch-ledger-error-ids").to_owned());
    }
    Ok(saved.ledger)
}

/// Makes `change` to the ledger `loaded`, and writes it.
pub fn change(repo: &Path, loaded: &Loaded, change: Change) -> Result<Loaded, String> {
    let mut ledger = loaded.ledger.clone();
    match change {
        Change::Put { mut entry, was } => {
            let old = ledger.entries.iter().find(|e| e.id == entry.id);
            if entry.id != 0 && old != Some(&*was) {
                return Err(crate::i18n::text("patch-ledger-error-entry").to_owned());
            }
            // One whose commit is gone can still be written about.
            if old.is_none_or(|old| old.commit != entry.commit) {
                entry.commit = git::resolve(repo, entry.commit.trim())?;
            }
            let taken = |e: &Entry| e.id != entry.id && e.commit == entry.commit;
            if ledger.entries.iter().any(taken) {
                return Err(crate::i18n::text("patch-ledger-error-twice").to_owned());
            }
            ledger.put(*entry);
        }
        Change::Remove(id) => ledger.entries.retain(|e| e.id != id),
        Change::Follow { id, was, commit } => {
            if ledger.entries.iter().any(|e| e.commit == commit) {
                return Err(crate::i18n::text("patch-ledger-error-twice").to_owned());
            }
            let entry = ledger.entries.iter_mut().find(|e| e.id == id);
            // What was found may be of a commit written down before.
            let Some(entry) = entry.filter(|e| e.commit == was) else {
                return Err(crate::i18n::text("patch-ledger-error-moved").to_owned());
            };
            entry.commit = commit;
        }
        Change::Upstream(name) => ledger.upstream = name,
        Change::Branch(name) => ledger.branch = name,
    }
    save(loaded, ledger)
}

/// Writes `ledger` in place of `loaded`, unless the file changed since that was read.
fn save(loaded: &Loaded, ledger: Ledger) -> Result<Loaded, String> {
    let saved = Saved {
        version: FORMAT,
        ledger,
    };
    let mut bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FILE {
        return Err(crate::i18n::text("patch-ledger-error-large").to_owned());
    }
    whole::replace(&loaded.file, loaded.raw.as_deref(), &bytes)?;
    Ok(Loaded {
        ledger: saved.ledger,
        file: loaded.file.clone(),
        raw: Some(bytes),
    })
}

#[cfg(test)]
mod tests;
