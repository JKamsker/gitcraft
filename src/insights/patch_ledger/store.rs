//! The ledger's file: `gitcraft/patch-ledger.json` in the repository's common git folder, so
//! every worktree finds the same one, on the repository's machine. It is written whole beside
//! the old one and renamed over it, and only while the file is still as it was read: another
//! window's or program's change is never overwritten. A file that can't be read, or that a later
//! gitcraft wrote, is an error, never taken for an empty ledger.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::{git, remote};

/// The version of the file's format.
const FORMAT: u32 = 1;
/// The largest file read; a ledger is a few lines of text for each patch.
const MAX_FILE: usize = 8 * 1024 * 1024;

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
}

impl Ledger {
    /// `entry` in place of the one with its id, or added with one of its own when that is 0.
    pub(super) fn put(&mut self, mut entry: Entry) {
        if entry.id == 0 {
            entry.id = self.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
            self.entries.push(entry);
        } else if let Some(old) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *old = entry;
        } else {
            self.entries.push(entry);
        }
    }
}

/// A change the user makes to the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The entry with its id written anew, or added when that is 0.
    Put(Entry),
    /// The entry with this id taken out.
    Remove(u64),
    /// The entry with this id is about this commit now.
    Follow {
        id: u64,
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
    let ask = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let out = git::run(Some(repo), &ask)?;
    let common = out.trim_end_matches(['\n', '\r']);
    if common.is_empty() {
        return Err(crate::i18n::text("patch-ledger-error-folder").to_owned());
    }
    let folder = remote::resolve(repo, common);
    Ok(remote::join(&folder, "gitcraft/patch-ledger.json"))
}

/// The ledger of the repository at `repo`: an empty one when there is no file yet.
pub fn load(repo: &Path) -> Result<Loaded, String> {
    let file = file_of(repo)?;
    let raw = read(&file)?;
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
    Ok(saved.ledger)
}

fn read(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match remote::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Makes `change` to the ledger `loaded`, and writes it.
pub fn change(repo: &Path, loaded: &Loaded, change: Change) -> Result<Loaded, String> {
    let mut ledger = loaded.ledger.clone();
    match change {
        Change::Put(mut entry) => {
            let old = ledger.entries.iter().find(|e| e.id == entry.id);
            // One whose commit is gone can still be written about.
            if old.is_none_or(|old| old.commit != entry.commit) {
                entry.commit = git::resolve(repo, entry.commit.trim())?;
            }
            let taken = |e: &Entry| e.id != entry.id && e.commit == entry.commit;
            if ledger.entries.iter().any(taken) {
                return Err(crate::i18n::text("patch-ledger-error-twice").to_owned());
            }
            ledger.put(entry);
        }
        Change::Remove(id) => ledger.entries.retain(|e| e.id != id),
        Change::Follow { id, commit } => {
            if let Some(entry) = ledger.entries.iter_mut().find(|e| e.id == id) {
                entry.commit = commit;
            }
        }
        Change::Upstream(name) => ledger.upstream = name,
        Change::Branch(name) => ledger.branch = name,
    }
    save(loaded, ledger)
}

/// Writes `ledger` in place of `loaded`, unless the file changed since that was read.
fn save(loaded: &Loaded, ledger: Ledger) -> Result<Loaded, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let saved = Saved {
        version: FORMAT,
        ledger,
    };
    let mut bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if read(&loaded.file)? != loaded.raw {
        return Err(crate::i18n::text("patch-ledger-error-changed").to_owned());
    }
    write_whole(&loaded.file, &bytes)?;
    Ok(Loaded {
        ledger: saved.ledger,
        file: loaded.file.clone(),
        raw: Some(bytes),
    })
}

/// Writes `bytes` to `file` whole or not at all.
fn write_whole(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(target) = remote::parse(file) {
        return write_there(&target, bytes);
    }
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(failed)?;
    let mut temp = file.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    let written = std::fs::File::create(&temp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, file));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(failed(e));
    }
    // The rename itself, kept across a crash where the filesystem allows it.
    let _ = crate::dir_sync::sync(folder);
    Ok(())
}

/// The script that writes its input to `file` on another machine, by a rename too.
fn write_script(file: &str) -> String {
    let dir = remote::sh_path(remote::parent_there(file));
    let file = remote::sh_path(file);
    format!(
        "mkdir -p -- {dir} || exit 1\n\
         t=$(mktemp {dir}/.patch-ledger.XXXXXX) || exit 1\n\
         trap 'rm -f \"$t\"' EXIT\n\
         cat > \"$t\" && mv -f -- \"$t\" {file}\n"
    )
}

fn write_there(target: &remote::Target, bytes: &[u8]) -> Result<(), String> {
    let request = remote::Request {
        script: write_script(&target.path),
        stdin: Some(bytes.to_vec()),
        ..remote::Request::default()
    };
    let out = remote::exec(&target.host, &request)?;
    if out.code == 0 {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests;
