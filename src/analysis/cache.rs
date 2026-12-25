//! The last results read from an analysis server, kept on this computer across restarts
//! (issue #203, slice 4): one small file per connection, project and branch or pull request,
//! holding the quality gate's observation and, when it was read, the consistent new-code report
//! of that same analysis. It never holds the token.
//!
//! A saved result is what the server *said*, with when: it is never proof of what the server
//! says now. Callers show it only as the last known result, and reuse its findings only for
//! the very analysis the server has just reported again ([`Saved::report_of`]).
//!
//! The files are a cache: one that is missing, damaged, too large, too old or another
//! version's is no result, and nothing here fails a read. Every function touches the disk:
//! call them from a background worker, never the UI thread.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use super::findings::Report;
use super::gate::{Analysis, Observation};
use super::{Query, Target};

/// The version of the files; another version's are no result.
const FORMAT: u32 = 1;
/// Results kept at most; the ones written longest ago go first.
pub(super) const MAX_FILES: usize = 64;
/// How long a result is kept that wasn't read again.
pub(super) const KEEP_FOR: Duration = Duration::from_secs(60 * 60 * 24 * 30);
/// The largest file written or read: a full report (1,000 findings) is well below it.
pub(super) const MAX_FILE: u64 = 4 * 1024 * 1024;
/// A temporary file older than this was left by a crash.
const STALE_TEMP: Duration = Duration::from_secs(60 * 60);
const TEMP: &str = ".tmp";

/// What was read for one query over one connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Saved {
    format: u32,
    /// Which connection read it, as the caller tells connections apart (no secret involved).
    pub connection: String,
    pub query: Query,
    pub observation: Observation,
    /// When the observation was read, Unix seconds.
    pub read: i64,
    /// The new-code results of `observation`'s analysis; [`Report::read`] says when.
    #[serde(with = "shared")]
    pub report: Option<Arc<Report>>,
}

/// A shared report as the report itself (serde's `rc` feature is not enabled).
mod shared {
    use super::{Arc, Report};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(super) fn serialize<S: Serializer>(
        report: &Option<Arc<Report>>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        report.as_deref().serialize(to)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<Arc<Report>>, D::Error> {
        Ok(Option::<Report>::deserialize(from)?.map(Arc::new))
    }
}

impl Saved {
    pub(crate) fn new(
        connection: String,
        query: Query,
        observation: Observation,
        read: i64,
        report: Option<Arc<Report>>,
    ) -> Self {
        Self {
            format: FORMAT,
            connection,
            query,
            observation,
            read,
            report,
        }
    }

    /// The report, when it is of exactly `analysis`: the same key, date and commit, and the
    /// commit is known. Reports of any other analysis are never handed out.
    pub(crate) fn report_of(&self, analysis: &Analysis) -> Option<&Arc<Report>> {
        let same = analysis.revision.is_some()
            && (analysis.key.is_some() || analysis.date.is_some())
            && self.observation.analysis.as_ref() == Some(analysis);
        self.report.as_ref().filter(|r| same && r.consistent)
    }
}

/// Where results are kept; without a folder nothing is kept or found.
#[derive(Clone, Debug, Default)]
pub(crate) struct Store {
    folder: Option<PathBuf>,
    /// [`Store::tokens`] when this was made: results read with an earlier token are neither
    /// kept nor found.
    tokens: u64,
}

/// Held while results are written or deleted, so that a read that was stopped, or that began
/// with another token, never puts back what was just deleted.
fn changing() -> MutexGuard<'static, ()> {
    static CHANGING: Mutex<()> = Mutex::new(());
    CHANGING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How often the saved results were cleared; a count per thread in tests, which share a process.
fn cleared<T>(with: impl FnOnce(&AtomicU64) -> T) -> T {
    #[cfg(test)]
    {
        thread_local!(static CLEARED: AtomicU64 = const { AtomicU64::new(0) });
        CLEARED.with(with)
    }
    #[cfg(not(test))]
    {
        static CLEARED: AtomicU64 = AtomicU64::new(0);
        with(&CLEARED)
    }
}

impl Store {
    /// The folder in gitcraft's own data (the portable one when gitcraft runs portable).
    /// Tests keep nothing unless they set a folder of their own.
    pub(crate) fn user() -> Self {
        #[cfg(test)]
        let folder = test_folder::get();
        #[cfg(not(test))]
        let folder = crate::portable::data_dir().map(|d| d.join("analysis"));
        Self {
            folder,
            tokens: Self::tokens(),
        }
    }

    /// Changes when a saved token was replaced or forgotten: what was read before may be what
    /// another account could see, and must not be shown any more.
    pub(crate) fn tokens() -> u64 {
        cleared(|count| count.load(Ordering::Relaxed))
    }

    /// Whether anything can be kept at all.
    pub(crate) fn keeps(&self) -> bool {
        self.folder.is_some()
    }

    /// The result saved for `query` over `connection`.
    pub(crate) fn load(&self, connection: &str, query: &Query) -> Option<Saved> {
        let file = self.folder.as_ref()?.join(name(connection, query));
        let mut bytes = Vec::new();
        fs::File::open(file)
            .ok()?
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > MAX_FILE {
            return None;
        }
        let saved: Saved = serde_json::from_slice(&bytes).ok()?;
        // The name is a hash: what the file says it is of decides.
        let ours = saved.format == FORMAT
            && saved.connection == connection
            && &saved.query == query
            && saved.observation.target == query.target;
        let age = crate::git::now().saturating_sub(saved.read);
        let fresh = u64::try_from(age).is_ok_and(|age| age <= KEEP_FOR.as_secs());
        (ours && fresh && self.tokens == Self::tokens()).then_some(saved)
    }

    /// Keeps `saved` in place of what was kept for its query, and lets go of the oldest
    /// results past the bounds. Keeps nothing for a task that was cancelled, or when a token
    /// changed since this store was made.
    pub(crate) fn save(&self, saved: &Saved) {
        let Some(folder) = &self.folder else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(saved) else {
            return;
        };
        if bytes.len() as u64 > MAX_FILE {
            return;
        }
        let file = folder.join(name(&saved.connection, &saved.query));
        let _changing = changing();
        if self.tokens != Self::tokens() || crate::tasks::cancellation().is_cancelled() {
            return;
        }
        if write_whole(folder, &file, &bytes).is_ok() {
            tidy(folder, SystemTime::now());
        }
    }

    /// Lets go of results past the bounds; done with every save, and when a tab opens, so that
    /// they also expire when nothing is saved any more.
    pub(crate) fn tidy(&self) {
        if let Some(folder) = &self.folder {
            tidy(folder, SystemTime::now());
        }
    }

    /// Lets go of the result of `query`, which the server has no analysis of (any more).
    pub(crate) fn forget(&self, connection: &str, query: &Query) {
        if let Some(folder) = &self.folder {
            let _ = fs::remove_file(folder.join(name(connection, query)));
        }
    }

    /// Lets go of every result of `project` over `connection`: it may not be read (any more),
    /// or its binding was removed.
    pub(crate) fn forget_project(&self, connection: &str, project: &str) {
        let prefix = project_part(connection, project);
        let _changing = changing();
        self.remove(|name| name.starts_with(&prefix));
    }

    /// Lets go of every result, here and in every tab: a saved token was replaced or forgotten,
    /// or a profile deleted, and the next reader may be another account.
    pub(crate) fn clear(&self) {
        let _changing = changing();
        cleared(|count| count.fetch_add(1, Ordering::Relaxed));
        self.remove(|name| name.ends_with(".json") || name.ends_with(TEMP));
    }

    /// [`Self::clear`] in the background, for callers on the UI thread.
    pub(crate) fn clear_soon(self) {
        if !self.keeps() {
            return;
        }
        // Without a worker the results expire by age.
        let _ = crate::tasks::pool().and_then(|pool| {
            pool.submit(
                crate::tasks::Cancellation::default(),
                crate::tasks::Priority::Interactive,
                None,
                Box::new(move || self.clear()),
            )
            .map_err(str::to_owned)
        });
    }

    fn remove(&self, which: impl Fn(&str) -> bool) {
        let files = self.folder.iter().filter_map(|f| fs::read_dir(f).ok());
        for entry in files.flatten().flatten() {
            if which(&entry.file_name().to_string_lossy()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn hash(parts: &[&str]) -> String {
    // As JSON, so that no two lists of parts read the same.
    let mut hash = format!("{:x}", md5::compute(serde_json::json!(parts).to_string()));
    hash.truncate(16);
    hash
}

/// What the names of every file of `project` over `connection` start with.
fn project_part(connection: &str, project: &str) -> String {
    format!("{}-", hash(&[connection, project]))
}

fn name(connection: &str, query: &Query) -> String {
    let target = match &query.target {
        Target::Branch(name) => hash(&["branch", name]),
        Target::PullRequest(key) => hash(&["pull-request", key]),
    };
    format!("{}{target}.json", project_part(connection, &query.project))
}

/// Writes `file` whole or not at all: another window may be reading it.
fn write_whole(folder: &Path, file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(folder)?;
    let mut temp = file.as_os_str().to_owned();
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    temp.push(format!(".{}-{n}{TEMP}", std::process::id()));
    let temp = PathBuf::from(temp);
    let written = create_private(&temp)
        .and_then(|mut f| f.write_all(bytes))
        .and_then(|()| fs::rename(&temp, file));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// A new file only its owner can read: findings of a private project quote its code's flaws.
/// (On Windows the folder decides: the user's data folder is private, a portable one may not be.)
fn create_private(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// Clears results past [`KEEP_FOR`] and beyond [`MAX_FILES`], and what a crash left.
fn tidy(folder: &Path, now: SystemTime) {
    let mut results: Vec<(Duration, PathBuf)> = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let age = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| now.duration_since(at).ok())
            .unwrap_or_default();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(TEMP) {
            if age > STALE_TEMP {
                let _ = fs::remove_file(entry.path());
            }
        } else if name.ends_with(".json") {
            results.push((age, entry.path()));
        }
    }
    results.sort();
    for (index, (age, path)) in results.iter().enumerate() {
        if index >= MAX_FILES || *age > KEEP_FOR {
            let _ = fs::remove_file(path);
        }
    }
}

/// The folder [`Store::user`] uses on this thread of a test.
#[cfg(test)]
pub(crate) mod test_folder {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    thread_local! {
        static FOLDER: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    /// Keeps results in `folder` until the guard is dropped.
    pub(crate) fn set(folder: &Path) -> Guard {
        FOLDER.with(|f| *f.borrow_mut() = Some(folder.to_owned()));
        Guard
    }

    pub(super) fn get() -> Option<PathBuf> {
        FOLDER.with(|f| f.borrow().clone())
    }

    pub(crate) struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FOLDER.with(|f| *f.borrow_mut() = None);
        }
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
