//! Git before 2.44 rejects `--no-lazy-fetch` ("unknown option"), which gitcraft passes to every
//! read, so none of them would work with the Git of Ubuntu 24.04 or Debian 12. Commands then get
//! a folder first in their PATH whose `git` is the wrapper that other machines with such a Git
//! get too (see `remote::session::legacy_git`): it leaves the option out in ordinary
//! repositories, and refuses partial clones instead of fetching silently.
//!
//! Not on Windows, where a script can't stand in for `git.exe`: `git::toplevel` says there that
//! the installed Git is too old.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

const WRAPPER: &str = include_str!("../remote/session/legacy_git.sh");
/// The line of the wrapper that says which Git it runs: here it is written into it, so that it
/// doesn't depend on the variables a command is given.
const REAL: &str = "real=$GITCRAFT_LEGACY_GIT\n";

/// A Git, and the folder of its wrapper when it needs one.
type Checked = (PathBuf, Option<PathBuf>);

/// The folder to put first in the PATH of commands that run `git`, the installed Git; `None`
/// when that knows the option. It is asked once: one updated later also works with the wrapper.
pub(super) fn wrapper_folder(git: &Path) -> Option<PathBuf> {
    static LAST: Mutex<Option<Checked>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, folder)) = last.as_ref().filter(|(checked, _)| checked == git) {
        return folder.clone();
    }
    let folder = is_old(git).then(|| install(git, &home()?)).flatten();
    *last = Some((git.to_owned(), folder.clone()));
    folder
}

/// Where the wrappers go: with gitcraft's own files, in tests among the temporary ones.
fn home() -> Option<PathBuf> {
    let data = if cfg!(test) {
        std::env::temp_dir().join(format!(
            "gitcraft-tests-{}",
            rustix::process::getuid().as_raw()
        ))
    } else {
        crate::portable::data_dir()?
    };
    Some(data.join("old-git"))
}

/// Whether `git` runs, but not with the option.
fn is_old(git: &Path) -> bool {
    let runs = |args: &[&str]| quiet(git).args(args).status().is_ok_and(|s| s.success());
    !runs(&["--no-lazy-fetch", "version"]) && runs(&["version"])
}

fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Writes the wrapper of `git` into a folder in `home`, which is given back once it runs.
fn install(git: &Path, home: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    // One for each Git: another gitcraft may run with another PATH.
    let mut hash = std::hash::DefaultHasher::new();
    git.hash(&mut hash);
    let folder = home.join(format!("{:016x}", hash.finish()));
    let mut private = std::fs::DirBuilder::new();
    private.recursive(true).mode(0o700).create(&folder).ok()?;
    // Whole or not at all: a command may be running the one there.
    let mut file = tempfile::NamedTempFile::new_in(&folder).ok()?;
    file.write_all(&wrapper(git)?).ok()?;
    let executable = std::fs::Permissions::from_mode(0o700);
    file.as_file().set_permissions(executable).ok()?;
    let to = folder.join("git");
    // Closed before it is run, or the system says that it is busy.
    file.into_temp_path().persist(&to).ok()?;
    // Not where scripts may not run (`noexec`).
    let works = quiet(&to).arg("version").status();
    works.is_ok_and(|s| s.success()).then_some(folder)
}

/// The wrapper that runs `git`.
fn wrapper(git: &Path) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;

    let (before, after) = WRAPPER.split_once(REAL)?;
    let mut script = before.as_bytes().to_vec();
    script.extend_from_slice(b"real='");
    for byte in git.as_os_str().as_bytes() {
        match byte {
            b'\'' => script.extend_from_slice(b"'\\''"),
            byte => script.push(*byte),
        }
    }
    script.extend_from_slice(b"'\n");
    script.extend_from_slice(after.as_bytes());
    Some(script)
}

/// `dirs` (a PATH) after `folder`.
pub(super) fn first(folder: &Path, dirs: &OsStr) -> Option<OsString> {
    let dirs = std::iter::once(folder.to_owned()).chain(std::env::split_paths(dirs));
    std::env::join_paths(dirs).ok()
}

#[cfg(test)]
mod tests;
