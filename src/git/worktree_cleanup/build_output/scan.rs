//! Reading a `target` folder, never through a link: its profiles (`debug`, `release`, those of
//! a target triple), what in them Cargo named, and how much it takes.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{File, Metadata};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use super::super::Footprint;
use super::super::files::sha256_hex;
use super::super::recovery::plain_dir;
use super::{Plan, Scope, names};

/// How many entries left alone are listed by name.
pub(super) const LISTED: usize = 32;
/// How long it is looked at, and how many entries: past either it is not deleted.
const TIME: Duration = Duration::from_secs(60);
const ENTRIES: u64 = 2_000_000;
/// The first line of a cache folder's tag (<https://bford.info/cachedir/>).
const SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// Whether Cargo made `target`: a plain folder with the tag it writes there.
pub(super) fn made_by_cargo(target: &Path) -> bool {
    plain_dir(target)
        && crate::safe_read::read_inside(target, "CACHEDIR.TAG", 4096).is_some_and(|tag| {
            tag.starts_with(SIGNATURE) && String::from_utf8_lossy(&tag).contains("created by cargo")
        })
}

/// The profiles' folders: `target/debug`, `target/x86_64-…/release`.
fn profiles(target: &Path) -> Vec<PathBuf> {
    let is_profile = |p: &Path| plain_dir(&p.join("deps")) && plain_dir(&p.join(".fingerprint"));
    let mut found = Vec::new();
    for (path, _) in entries(target).unwrap_or_default() {
        if !plain_dir(&path) {
            continue;
        }
        if is_profile(&path) {
            found.push(path);
            continue;
        }
        let nested = entries(&path).unwrap_or_default().into_iter();
        found.extend(
            nested
                .map(|(p, _)| p)
                .filter(|p| plain_dir(p) && is_profile(p)),
        );
    }
    found
}

/// The entries of `folder` by name, with what each is itself (not what it links to).
fn entries(folder: &Path) -> std::io::Result<Vec<(PathBuf, Metadata)>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        found.push((path, meta));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// Cargo's locks, held until dropped.
#[derive(Default)]
pub(super) struct Locks(Vec<File>);

impl Drop for Locks {
    fn drop(&mut self) {
        // Closing alone can leave them held by a child started meanwhile (see
        // `recovery::lock`).
        for file in &self.0 {
            let _ = file.unlock();
        }
    }
}

/// Cargo's locks of every profile, held: `None` when a build has one, or one can't be taken.
pub(super) fn lock(target: &Path) -> Option<Locks> {
    let mut locks = Locks::default();
    let held = &mut locks.0;
    for profile in profiles(target) {
        let before = held.len();
        for name in names::LOCKS {
            let path = profile.join(name);
            if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                continue;
            }
            let file = File::options().read(true).write(true).open(path).ok()?;
            file.try_lock().ok()?;
            held.push(file);
        }
        // A profile Cargo built in has one: without it, a build could not be told.
        if held.len() == before {
            return None;
        }
    }
    Some(locks)
}

/// What of `target` Cargo made, and what is left alone.
pub(super) fn target(target: &Path) -> Plan {
    let mut plan = Plan::default();
    let mut tally = Tally::new();
    let profiles = profiles(target);
    leave(&mut plan, target, |path| {
        profiles.iter().any(|p| p.starts_with(path))
            || ["CACHEDIR.TAG", ".rustc_info.json"]
                .iter()
                .any(|n| path.ends_with(n))
    });
    for profile in &profiles {
        for folder in names::FOLDERS {
            let path = profile.join(folder);
            if plain_dir(&path) {
                scope(&mut plan, &mut tally, path, folder);
            }
        }
    }
    // The finished binaries, beside the folders above, are links to files in them.
    for profile in &profiles {
        linked(&mut plan, &mut tally, profile);
        linked(&mut plan, &mut tally, &profile.join("examples"));
        leave(&mut plan, profile, |path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            names::FOLDERS.contains(&name) || names::LOCKS.contains(&name)
        });
        if let Some(parent) = profile.parent().filter(|p| *p != target) {
            leave(&mut plan, parent, |path| {
                profiles.iter().any(|p| p == path) || path.ends_with("CACHEDIR.TAG")
            });
        }
    }
    let planned = |path: &PathBuf| {
        plan.scopes.iter().any(|s| {
            path.parent() == Some(&s.folder)
                && path
                    .file_name()
                    .is_some_and(|n| s.names.iter().any(|m| m == n))
        })
    };
    let mut kept: Vec<PathBuf> = plan.kept.iter().filter(|p| !planned(p)).cloned().collect();
    kept.sort();
    kept.dedup();
    plan.kept_count = kept.len();
    kept.truncate(LISTED);
    plan.kept = kept;
    plan.size = tally.size();
    plan.fingerprint = sha256_hex(&tally.marks.finalize());
    plan
}

/// Notes the entries of `folder` that are not `known` as left alone.
fn leave(plan: &mut Plan, folder: &Path, known: impl Fn(&Path) -> bool) {
    let found = entries(folder).unwrap_or_default().into_iter();
    plan.kept
        .extend(found.map(|(p, _)| p).filter(|p| !known(p)));
}

/// Takes the entries of the profile's `folder`, at `path`, that Cargo named.
fn scope(plan: &mut Plan, tally: &mut Tally, path: PathBuf, folder: &str) {
    let Ok(found) = entries(&path) else {
        tally.complete = false;
        return;
    };
    let mut names: Vec<OsString> = Vec::new();
    for (entry, meta) in found {
        let name = entry.file_name().unwrap_or_default();
        let plain = !meta.file_type().is_symlink();
        let ours = plain
            && name
                .to_str()
                .is_some_and(|n| names::made_by_cargo(folder, n, meta.is_dir()));
        let cloned = ours && folder == "build" && tally.has_repository(&entry);
        if ours && !cloned {
            tally.add(&entry, &meta);
            names.push(name.to_owned());
        } else {
            plan.kept.push(entry);
        }
    }
    if !names.is_empty() {
        plan.scopes.push(Scope {
            folder: path,
            names,
        });
    }
}

/// Takes the files of `folder` that are links to one already taken.
fn linked(plan: &mut Plan, tally: &mut Tally, folder: &Path) {
    let mut names = Vec::new();
    for (path, meta) in entries(folder).unwrap_or_default() {
        let taken = (plan.scopes.iter().filter(|s| s.folder == folder))
            .any(|s| s.names.iter().any(|n| path.ends_with(n)));
        if !taken && meta.is_file() && tally.linked(&path, &meta) {
            tally.add(&path, &meta);
            names.extend(path.file_name().map(ToOwned::to_owned));
        }
    }
    if !names.is_empty() {
        plan.scopes.push(Scope {
            folder: folder.to_owned(),
            names,
        });
    }
}

/// A file with more than one name: how many it has, how many were seen, and its size.
struct Linked {
    names: u64,
    seen: u64,
    bytes: u64,
}

struct Tally {
    marks: Sha256,
    links: HashMap<(u64, u64), Linked>,
    files: u64,
    bytes: u64,
    entries: u64,
    until: Instant,
    complete: bool,
}

impl Tally {
    fn new() -> Self {
        Self {
            marks: Sha256::new(),
            links: HashMap::new(),
            files: 0,
            bytes: 0,
            entries: 0,
            until: Instant::now() + TIME,
            complete: true,
        }
    }

    /// Counts `path` and all it holds.
    fn add(&mut self, path: &Path, meta: &Metadata) {
        let mut stack = vec![(path.to_owned(), meta.clone())];
        while let Some((at, meta)) = stack.pop() {
            self.entries += 1;
            if self.entries > ENTRIES
                || Instant::now() > self.until
                || crate::tasks::cancellation().is_cancelled()
            {
                self.complete = false;
                return;
            }
            let modified = (meta.modified().ok())
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            self.marks
                .update(format!("{at:?}\0{}\0{modified}\0", meta.len()).as_bytes());
            if meta.is_dir() {
                match entries(&at) {
                    Ok(found) => stack.extend(found),
                    Err(_) => self.complete = false,
                }
            } else {
                self.file(&at, &meta);
            }
        }
    }

    /// Whether the folder `path` holds a repository somewhere (a build script's clone): it is
    /// left alone.
    fn has_repository(&mut self, path: &Path) -> bool {
        let mut stack = vec![path.to_owned()];
        while let Some(at) = stack.pop() {
            if Instant::now() > self.until {
                self.complete = false;
                break;
            }
            let Ok(found) = entries(&at) else {
                self.complete = false;
                continue;
            };
            let has = |name: &str| found.iter().any(|(path, _)| path.ends_with(name));
            if has(".git") || super::super::unseen::bare(has) {
                return true;
            }
            for (path, meta) in found {
                if meta.is_dir() {
                    stack.push(path);
                }
            }
        }
        false
    }

    fn file(&mut self, path: &Path, meta: &Metadata) {
        let Some((id, names)) = other_names(path, meta) else {
            self.files += 1;
            self.bytes += meta.len();
            return;
        };
        let bytes = meta.len();
        let new = || Linked {
            names,
            seen: 0,
            bytes,
        };
        self.links.entry(id).or_insert_with(new).seen += 1;
    }

    fn linked(&self, path: &Path, meta: &Metadata) -> bool {
        other_names(path, meta).is_some_and(|(id, _)| self.links.contains_key(&id))
    }

    fn size(&self) -> Footprint {
        let whole = self.links.values().filter(|l| l.seen >= l.names);
        let (files, bytes) = whole.fold((0, 0), |(n, b), l| (n + 1, b + l.bytes));
        Footprint {
            files: self.files + files,
            bytes: self.bytes + bytes,
            complete: self.complete,
        }
    }
}

/// For a file with several names, which file it is and how many it has.
#[cfg(unix)]
fn other_names(_: &Path, meta: &Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt;
    (meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

/// There a file has to be opened to tell: only those of the kinds Cargo gives a second name.
#[cfg(windows)]
fn other_names(path: &Path, _: &Metadata) -> Option<((u64, u64), u64)> {
    let kind = path.extension()?.to_str()?;
    if !matches!(kind, "exe" | "dll" | "lib" | "pdb" | "rlib" | "a") {
        return None;
    }
    let file = File::open(path).ok()?;
    let about = winapi_util::file::information(&file).ok()?;
    let id = (about.volume_serial_number(), about.file_index());
    (about.number_of_links() > 1).then(|| (id, about.number_of_links()))
}
