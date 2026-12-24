//! What a worktree holds that `git status` says nothing about, and that would go with it:
//! its submodules' own repositories, edits git was told not to look for, and other worktrees
//! inside it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::Blocker;
use crate::git::{self, Worktree};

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
        } else if tag == b'S' || tag.is_ascii_lowercase() {
            // `skip-worktree` or `assume-unchanged`; one a sparse checkout left out isn't there.
            unwatched += usize::from(exists(path, name, None));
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
