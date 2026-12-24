//! What a worktree holds that `git status` says nothing about, and that would go with it:
//! its submodules' own repositories, edits git was told not to look for, other worktrees
//! inside it, and repositories in ignored folders.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::Blocker;
use crate::git::{self, Worktree};

/// The most repositories in ignored folders that are named, and how long they are looked for.
const REPOSITORIES: usize = 20;
const LOOK_FOR: Duration = Duration::from_secs(10);

/// The private git folder of the worktree at `path`, asked of git now: elsewhere its answers are
/// remembered for a while, and here another worktree may have been at `path` before.
pub(super) fn git_dir(path: &Path) -> Result<PathBuf, String> {
    let args = ["--no-optional-locks", "rev-parse", "--absolute-git-dir"];
    git::run(Some(path), &args).map(|out| PathBuf::from(out.trim_end_matches(['\r', '\n'])))
}

pub(super) fn blockers(path: &Path, out: &mut Vec<Blocker>) -> Result<(), String> {
    // A linked worktree's submodules are cloned in its private git folder.
    let modules = git_dir(path)?.join("modules");
    let mut submodules = std::fs::read_dir(modules).is_ok_and(|mut found| found.next().is_some());
    let mut unwatched = 0;
    let index = git::run_bytes(Some(path), &["ls-files", "-z", "-v", "--stage"])?;
    // `<tag> <mode> <object> <stage>\t<path>`
    for entry in index.split(|b| *b == 0) {
        let Some(tab) = entry.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let (about, name) = (&entry[..tab], &entry[tab + 1..]);
        let tag = about.first().copied().unwrap_or_default();
        if about.get(1..).is_some_and(|a| a.starts_with(b" 160000 ")) {
            submodules |= exists(path, name, Some(".git"));
        } else if tag.eq_ignore_ascii_case(&b'S') {
            // `skip-worktree`: one a sparse checkout left out isn't there.
            unwatched += usize::from(exists(path, name, None));
        } else if tag.is_ascii_lowercase() {
            // `assume-unchanged`: that it was deleted isn't said either.
            unwatched += 1;
        }
    }
    if submodules {
        out.push(Blocker::Submodules);
    }
    if unwatched > 0 {
        out.push(Blocker::Unwatched(unwatched));
    }
    Ok(())
}

/// Whether the file `name` of the index, or `inner` in it, is in `root`; a name that can't be
/// said here counts as there.
fn exists(root: &Path, name: &[u8], inner: Option<&str>) -> bool {
    let Ok(name) = std::str::from_utf8(name) else {
        return true;
    };
    let mut path = root.join(name);
    path.extend(inner.map(OsStr::new));
    path.symlink_metadata().is_ok()
}

/// Another worktree of the repository inside the one at `path`.
pub(super) fn nested(path: &Path, listed: &[Worktree]) -> Option<PathBuf> {
    let root = path.canonicalize().ok()?;
    (listed.iter().filter(|w| !w.bare && w.prunable.is_none()))
        .filter_map(|w| w.path.canonicalize().ok())
        .find(|at| *at != root && at.starts_with(&root))
}

/// Whether a folder is a repository without a worktree, by whether it `has` an entry.
pub(super) fn bare(has: impl Fn(&str) -> bool) -> bool {
    ["HEAD", "objects", "refs"].into_iter().all(has)
}

/// The folders among the `ignored` entries of the worktree at `root` that are repositories of
/// their own, the first [`REPOSITORIES`] of them. Git lists only the ignored folder they are in.
pub(super) fn repositories(root: &Path, ignored: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders: Vec<PathBuf> = (ignored.iter().filter_map(|rel| rel.strip_suffix('/')))
        .map(|rel| root.join(rel))
        .collect();
    let deadline = Instant::now() + LOOK_FOR;
    while let Some(folder) = folders.pop() {
        if found.len() == REPOSITORIES || Instant::now() > deadline {
            break;
        }
        if folder.join(".git").symlink_metadata().is_ok() || bare(|name| folder.join(name).exists())
        {
            let name = folder.strip_prefix(root).unwrap_or(&folder);
            found.push(name.to_string_lossy().replace('\\', "/"));
            continue;
        }
        let entries = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        // Not through links: the type is the entry's own.
        folders.extend(
            (entries.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))).map(|e| e.path()),
        );
    }
    found.sort();
    found
}
