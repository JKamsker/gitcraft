//! The contexts held for whoever moves or writes them, one at a time: the tab's jobs run beside
//! each other, and another gitcraft may have the same repository open.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long another holder is waited for: each holds the contexts for a few git commands.
const WAIT: Duration = Duration::from_secs(10);

/// The contexts of a repository, held until this is dropped.
pub(super) enum Held {
    /// By a lock on this file, which keeps out other jobs here and other processes alike.
    File { _file: File },
    /// Against other jobs here only: the filesystem has no locks (some network ones).
    Here { _guard: MutexGuard<'static, ()> },
}

/// Holds the contexts in `folder`.
pub(super) fn hold(folder: &Path) -> Result<Held, String> {
    static HERE: Mutex<()> = Mutex::new(());
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    std::fs::create_dir_all(folder).map_err(failed)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join("lock"))
        .map_err(failed)?;
    let until = Instant::now() + WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Held::File { _file: file }),
            Err(TryLockError::Error(_)) => {
                let guard = HERE.lock().unwrap_or_else(PoisonError::into_inner);
                return Ok(Held::Here { _guard: guard });
            }
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(crate::i18n::text("task-context-held").to_owned());
            }
        }
    }
}
