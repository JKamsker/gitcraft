//! Reading one coverage report and judging how far it can be trusted for a revision: what the
//! Insights map and the diff's coverage gutter both rest on, so the two never disagree about
//! whether a report is current.
use std::sync::Arc;

use super::read::{read_sidecar, read_sidecar_tree};
use super::*;

/// When the file at `path` was last modified, if that can be told here.
pub(super) fn modified(path: &Path) -> Option<i64> {
    if crate::remote::is_remote(path) {
        return None;
    }
    let time = std::fs::metadata(path).ok()?.modified().ok()?;
    let secs = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    i64::try_from(secs).ok()
}

/// Where a report named `name` (relative to the repository, or absolute on the machine the
/// repository is on) is.
pub(super) fn report_path(repo: &Path, name: &str) -> PathBuf {
    if crate::remote::is_remote(repo) {
        crate::remote::resolve(repo, name)
    } else if Path::new(name).is_absolute() {
        PathBuf::from(name)
    } else {
        repo.join(name)
    }
}

/// When commit `sha` was committed (seconds since the epoch; 0 when git doesn't say).
pub(super) fn committed_at(repo: &Path, sha: &str) -> Result<i64, String> {
    Ok(git::run(Some(repo), &["log", "-1", "--format=%ct", sha])?
        .trim()
        .parse()
        .unwrap_or(0))
}

/// The reports `found` and the one picked (`name`), with their `.sha` files: not changes to
/// look at, even when they show up as untracked files.
pub(super) fn report_files(found: &[String], name: Option<&str>) -> HashSet<String> {
    found
        .iter()
        .map(String::as_str)
        .chain(name)
        .flat_map(|r| [r.to_owned(), format!("{r}{SIDECAR}")])
        .collect()
}

/// A report as read, before it is judged for a revision.
pub(super) struct Read {
    pub(super) report: Arc<Report>,
    /// What its `.sha` holds, if it has one.
    pub(super) recorded: Option<String>,
    /// The staged tree its `.sha` records (`tree <id>`), if it records one.
    pub(super) tree: Option<String>,
    /// When it was written (seconds since the epoch), when that could be told.
    pub(super) written: Option<i64>,
}

impl Read {
    /// Whether its `.sha` names commit `sha`, as [`judge`] takes it.
    pub(super) fn names(&self, sha: &str) -> bool {
        self.recorded
            .as_deref()
            .is_some_and(|r| r.len() >= 7 && sha.starts_with(r))
    }

    /// What it says it is, judged `freshness`.
    pub(super) fn found(&self, name: &str, freshness: Freshness) -> Found {
        Found {
            path: name.to_owned(),
            format: self.report.format,
            tests: self.report.tests.clone(),
            per_test: self.report.per_test(),
            files: self.report.files.len(),
            recorded: self.recorded.clone(),
            tree: self.tree.clone(),
            freshness,
            written: self.written,
            ci_run: None,
            ci_merge: false,
        }
    }
}

/// Reads the report `name` (parsed again only when its file changed, see [`cache`]) and its
/// `.sha`.
pub(super) fn read(repo: &Path, name: &str) -> Result<Read, String> {
    let path = report_path(repo, name);
    let report = super::cache::parsed(repo, &path, name)?;
    let sidecar = path.with_file_name(format!(
        "{}{SIDECAR}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    let text = crate::remote::read_to_string(&sidecar).ok();
    Ok(Read {
        report,
        recorded: text.as_deref().and_then(read_sidecar),
        tree: text.as_deref().and_then(read_sidecar_tree),
        written: modified(&path),
    })
}

/// Whether one of the working tree's `changed` files (that still exist) was modified after a
/// report written at `written` (`None`: not known).
pub(super) fn edited_after(repo: &Path, written: Option<i64>, changed: &[&str]) -> Option<bool> {
    written.and_then(|w| {
        let times: Option<Vec<i64>> = changed.iter().map(|f| modified(&repo.join(f))).collect();
        times.map(|t| t.into_iter().any(|m| m > w))
    })
}

/// A report read and judged.
pub(super) struct Loaded {
    pub(super) report: Arc<Report>,
    pub(super) found: Found,
}

impl Loaded {
    /// The report CI made for commit `sha` of `repo`, when the user had it downloaded.
    fn imported(repo: &Path, sha: &str) -> Option<Result<Self, String>> {
        let stored = || super::ci_import::store::stored(repo, sha);
        let (mut import, source) = stored()?;
        let mut report = super::cache::imported(&import, &source);
        // Another import may take its place meanwhile: what is said of one isn't of the other.
        for _ in 0..3 {
            match stored() {
                Some((now, _)) if now != import => import = now,
                _ => break,
            }
            report = super::cache::imported(&import, &source);
        }
        Some(report.map(|report| Self {
            found: Found {
                path: import.label(),
                format: report.format,
                tests: report.tests.clone(),
                per_test: report.per_test(),
                files: report.files.len(),
                recorded: import.revision().map(str::to_owned),
                tree: None,
                freshness: import.freshness(sha),
                written: None,
                ci_run: Some(import.run),
                ci_merge: import.of_merge(),
            },
            report,
        }))
    }

    /// The report for commit `sha`: `here`, the one in the repository, when it can be shown to
    /// be of that commit, else the one downloaded from CI for it, else `here` after all.
    pub(super) fn best(
        here: Option<Result<Self, String>>,
        repo: &Path,
        sha: &str,
    ) -> Result<Option<Self>, String> {
        let matches = |l: &Self| l.found.freshness.evidence != Evidence::Unknown;
        match here {
            Some(Ok(loaded)) if matches(&loaded) => Ok(Some(loaded)),
            here => Self::imported(repo, sha).or(here).transpose(),
        }
    }
}

/// Reads the report `name` and judges it for the lines of `ask` at commit `sha` (HEAD for the
/// working tree), committed at `committed`. `changed`: the working tree's changed files that
/// still exist (only asked about for [`Ask::WorkTree`]), to tell whether one was edited after
/// the report was written.
pub(super) fn read_report(
    repo: &Path,
    name: &str,
    ask: &Ask,
    sha: &str,
    committed: i64,
    changed: &[&str],
) -> Result<Loaded, String> {
    let read = read(repo, name)?;
    let edited = (*ask == Ask::WorkTree)
        .then(|| edited_after(repo, read.written, changed))
        .flatten();
    let mut freshness = judge(
        read.recorded.as_deref(),
        ask,
        sha,
        read.written,
        committed,
        edited,
    );
    // A report of a staged snapshot only: no commit's, so unknown here, but not unrecorded.
    if let (None, Some(tree)) = (&read.recorded, &read.tree) {
        freshness.said = format!(
            "its .sha records only the staged tree {}, which isn't a commit",
            &tree[..tree.len().min(8)]
        );
    }
    Ok(Loaded {
        found: read.found(name, freshness),
        report: read.report,
    })
}

/// How far a report whose `.sha` records the staged tree `tree` can be trusted for the index's
/// lines: observed when the index holds exactly that tree now (`holds`), else known not to
/// match, since what is staged was changed after it was measured.
pub(super) fn judge_staged(tree: &str, holds: bool) -> Freshness {
    let short = &tree[..tree.len().min(8)];
    if holds {
        Freshness {
            evidence: Evidence::Observed,
            said: format!("its .sha records the staged tree {short}, which the index holds"),
            stale: None,
        }
    } else {
        Freshness {
            evidence: Evidence::Unknown,
            said: format!("its .sha records the staged tree {short}"),
            stale: Some(format!(
                "it was made from the staged tree {short}, not what is staged now"
            )),
        }
    }
}
