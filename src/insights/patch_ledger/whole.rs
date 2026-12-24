//! Replacing the ledger's file whole, and only while it still holds what was read. Compared and
//! renamed under a lock file (`patch-ledger.json.lock`, made as Git makes its own), so that of
//! two gitcrafts writing at once, on this machine or another, the later one is refused.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::i18n::{message, text};
use crate::remote;

/// How often, and how long apart, another writer's lock is waited for: one holds it for the
/// moment that writing takes.
const TRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(100);

/// What the script for another machine ends with when it wrote nothing.
const CHANGED: i32 = 41;
const LOCKED: i32 = 42;

pub(super) fn read(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match remote::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Writes `bytes` to `file`, whole or not at all, unless it holds something else than `was`
/// (`None`: it wasn't there).
pub(super) fn replace(file: &Path, was: Option<&[u8]>, bytes: &[u8]) -> Result<(), String> {
    if let Some(target) = remote::parse(file) {
        return replace_there(&target, file, was, bytes);
    }
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    let folder = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).map_err(failed)?;
    // Written first, then renamed over the file: the lock is the new file too.
    let (lock, mut new) = Lock::take(file)?;
    if read(file)?.as_deref() != was {
        return Err(changed());
    }
    // As others may read and write it now, where that can be kept.
    if let Ok(before) = std::fs::metadata(file) {
        let _ = std::fs::set_permissions(&lock.0, before.permissions());
    }
    new.write_all(bytes)
        .and_then(|()| new.sync_all())
        .map_err(failed)?;
    drop(new);
    std::fs::rename(&lock.0, file).map_err(failed)?;
    // The rename itself, kept across a crash where the filesystem allows it.
    let _ = crate::dir_sync::sync(folder);
    lock.renamed();
    Ok(())
}

fn changed() -> String {
    text("patch-ledger-error-changed").to_owned()
}

fn locked(lock: &str) -> String {
    message("patch-ledger-error-locked", &[("file", lock.into())])
}

fn lock_name(file: &str) -> String {
    format!("{file}.lock")
}

/// The lock file, removed when it isn't renamed over what it guards.
struct Lock(PathBuf);

impl Lock {
    fn take(file: &Path) -> Result<(Self, std::fs::File), String> {
        let mut path = file.as_os_str().to_owned();
        path.push(".lock");
        let path = PathBuf::from(path);
        for tried in 1.. {
            let made = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path);
            match made {
                Ok(new) => return Ok((Self(path), new)),
                Err(e) if e.kind() != ErrorKind::AlreadyExists => {
                    return Err(format!("{}: {e}", path.display()));
                }
                Err(_) if tried >= TRIES => break,
                Err(_) => std::thread::sleep(PAUSE),
            }
        }
        Err(locked(&path.display().to_string()))
    }

    /// It is the file now: another writer's lock may be there already.
    fn renamed(self) {
        std::mem::forget(self);
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The script that does the same on another machine. Its input is `old` bytes the file must hold
/// (`None`: it must not be there), then `new` bytes to write.
fn script(file: &str, old: Option<usize>, new: usize) -> String {
    let dir = remote::sh_path(remote::parent_there(file));
    let lock = remote::sh_path(&lock_name(file));
    let file = remote::sh_path(file);
    let same = match old {
        Some(old) => format!(
            "test -e {file} || exit {CHANGED}\n\
             head -c {old} \"$t\" | cmp -s - {file}"
        ),
        None => format!("test ! -e {file}"),
    };
    let from = old.unwrap_or(0) + 1;
    let all = old.unwrap_or(0) + new;
    format!(
        "mkdir -p -- {dir} || exit 1\n\
         l={lock}\n\
         t=$(mktemp {dir}/.patch-ledger.XXXXXX) || exit 1\n\
         trap 'rm -f \"$t\"' EXIT\n\
         trap 'exit 1' HUP INT TERM\n\
         cat > \"$t\" || exit 1\n\
         test $(wc -c < \"$t\") -eq {all} || {{ echo 'input cut short' >&2; exit 1; }}\n\
         n=0\n\
         until (set -C; : > \"$l\") 2>/dev/null; do\n\
         n=$((n+1))\n\
         test $n -lt 5 || exit {LOCKED}\n\
         sleep 1\n\
         done\n\
         trap 'rm -f \"$t\" \"$l\"' EXIT\n\
         {same}\n\
         case $? in 0) ;; 1) exit {CHANGED} ;; *) exit 1 ;; esac\n\
         test ! -e {file} || cp -p -- {file} \"$l\" 2>/dev/null\n\
         chmod u+w \"$l\" || exit 1\n\
         tail -c +{from} \"$t\" > \"$l\" || exit 1\n\
         sync \"$l\" 2>/dev/null || sync\n\
         mv -f -- \"$l\" {file} || exit 1\n\
         trap 'rm -f \"$t\"' EXIT\n"
    )
}

fn replace_there(
    target: &remote::Target,
    file: &Path,
    was: Option<&[u8]>,
    bytes: &[u8],
) -> Result<(), String> {
    let request = remote::Request {
        script: script(&target.path, was.map(<[u8]>::len), bytes.len()),
        stdin: Some([was.unwrap_or_default(), bytes].concat()),
        ..remote::Request::default()
    };
    let out = remote::exec(&target.host, &request)?;
    match out.code {
        0 => Ok(()),
        CHANGED => Err(changed()),
        LOCKED => Err(locked(&lock_name(&file.display().to_string()))),
        _ => Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()),
    }
}

#[cfg(test)]
mod tests;
