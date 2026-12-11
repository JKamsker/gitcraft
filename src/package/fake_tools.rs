//! Stand-ins for `cargo` and `npm` in tests: small scripts that print what the test wrote for
//! the exact command line they are given, and record each command line, so no test needs the
//! real tools installed or waits on them. They fail on a command line they weren't given.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The stand-ins in place: (repository, tool, script). By repository rather than by thread, as
/// the package panel runs its tools on workers, and tests in parallel use their own folders.
static STAND_INS: Mutex<Vec<(PathBuf, String, PathBuf)>> = Mutex::new(Vec::new());

fn stand_ins() -> std::sync::MutexGuard<'static, Vec<(PathBuf, String, PathBuf)>> {
    STAND_INS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The script standing in for `program` when it is run in `dir`, if a test put one in place for
/// the repository holding it.
pub(crate) fn stand_in(dir: &Path, program: &str) -> Option<PathBuf> {
    stand_ins()
        .iter()
        .find(|(repo, name, _)| name == program && dir.starts_with(repo))
        .map(|(_, _, script)| script.clone())
}

/// A fake tool, in place of the real one in a repository until it is dropped.
pub(crate) struct FakeTool {
    repo: PathBuf,
    name: String,
    dir: PathBuf,
}

impl FakeTool {
    /// Puts a fake `name` in place for whatever runs it in `repo` (or below it).
    pub(crate) fn install(name: &str, repo: &Path) -> Result<Self, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gitcraft-fake-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("answers")).map_err(|e| e.to_string())?;
        let script = write_script(&dir, name)?;
        stand_ins().push((repo.to_owned(), name.to_owned(), script));
        Ok(Self {
            repo: repo.to_owned(),
            name: name.to_owned(),
            dir,
        })
    }

    /// What it prints when run with exactly `args`.
    pub(crate) fn answer(&self, args: &[&str], output: &str) -> Result<(), String> {
        std::fs::write(self.dir.join("answers").join(args.join(" ")), output)
            .map_err(|e| e.to_string())
    }

    /// The command lines it was run with, in order.
    pub(crate) fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for FakeTool {
    fn drop(&mut self) {
        stand_ins().retain(|(repo, name, _)| *repo != self.repo || *name != self.name);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
fn write_script(dir: &Path, name: &str) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join(name);
    std::fs::write(
        &script,
        "#!/bin/sh\ndir=$(dirname \"$0\")\nprintf '%s\\n' \"$*\" >> \"$dir/calls\"\nexec cat \"$dir/answers/$*\"\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    Ok(script)
}

/// A batch file: the command lines the tests use need no quoting, so `%*` is them as given.
#[cfg(windows)]
fn write_script(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let script = dir.join(format!("{name}.cmd"));
    std::fs::write(
        &script,
        "@echo off\r\n>>\"%~dp0calls\" echo %*\r\ntype \"%~dp0answers\\%*\"\r\nexit /b %errorlevel%\r\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(script)
}
