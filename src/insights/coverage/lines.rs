//! What the coverage report says of some lines of one file, as a diff shows them (#173 item
//! 8): the report found the way the Insights map finds it, judged by the same rule
//! ([`judge`]) and classified by the same mapping ([`mapping::classify`]). Nothing here is
//! taken from a report that can't be shown to be of the revision: those lines are unknown.

use super::read::{find_reports, work_tree_files};
use super::report::{self, Loaded, committed_at, report_files};
use super::*;

/// The side of a diff the lines are numbered on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    /// A commit's file (`rev` resolves to it).
    Commit(String),
    /// The working tree's file.
    WorkTree,
    /// The index's file: measured lines only when the report's `.sha` records the staged tree
    /// the index holds, or (a report of HEAD) when the file is what the working tree holds.
    Index,
}

/// What is known of the lines asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinesCoverage {
    /// The report used, and how far it is trusted; `None`: no report was found.
    pub found: Option<Found>,
    /// The revision the lines are of: the commit, or HEAD for the working tree and index.
    pub sha: String,
    /// The report has an entry for the file.
    pub in_report: bool,
    /// The file's staged version isn't what the working tree holds (only for [`Side::Index`]
    /// with a report of HEAD), so the report, measured on the working tree, says nothing of its
    /// lines.
    pub index_differs: bool,
    /// For [`Side::Index`] with a report whose `.sha` records a staged tree
    /// ([`Found::tree`]): whether the index holds exactly that tree now. `None` otherwise.
    pub staged: Option<bool>,
    /// Each line asked about, by its number on the side, and what is known of it.
    pub lines: Vec<(u32, LineCov)>,
}

impl LinesCoverage {
    /// How far what it says of the lines is trusted.
    pub fn evidence(&self) -> Evidence {
        match &self.found {
            Some(found) if !self.index_differs => found.freshness.evidence,
            _ => Evidence::Unknown,
        }
    }
}

/// What the first report in the usual places (or, for a commit, the one downloaded from CI
/// when that one can't be shown to be of it) says of `lines` (numbers on `side`) of `path`.
pub fn of_lines(
    repo: &Path,
    side: &Side,
    path: &str,
    lines: &[u32],
) -> Result<LinesCoverage, String> {
    let (ask, rev) = match side {
        Side::Commit(rev) => (Ask::Commit(rev.clone()), rev.as_str()),
        Side::WorkTree | Side::Index => (Ask::WorkTree, "HEAD"),
    };
    let sha = if is_full_id(rev) {
        rev.to_ascii_lowercase()
    } else {
        git::resolve(repo, rev)?
    };
    let reports = find_reports(repo);
    let mut from = From::default();
    let here = reports
        .first()
        .map(|name| here(repo, side, path, (&ask, &sha), (&reports, name), &mut from));
    // The report CI made for a commit is of its files only, not of uncommitted changes.
    let loaded = match side {
        Side::Commit(_) => Loaded::best(here, repo, &sha)?,
        Side::WorkTree | Side::Index => here.transpose()?,
    };
    let Some(loaded) = loaded else {
        return Ok(LinesCoverage {
            found: None,
            sha,
            in_report: false,
            index_differs: false,
            staged: None,
            lines: lines.iter().map(|&n| (n, LineCov::Unknown)).collect(),
        });
    };
    let root = super::cache::toplevel(repo)?;
    let entry = loaded.report.file(path, &root).map(|(f, _)| f);
    let mut out = LinesCoverage {
        found: Some(loaded.found),
        sha,
        in_report: entry.is_some(),
        index_differs: from.index_differs,
        staged: from.staged,
        lines: Vec::new(),
    };
    let evidence = out.evidence();
    out.lines = lines
        .iter()
        .map(|&n| (n, mapping::classify(entry, n, evidence)))
        .collect();
    Ok(out)
}

/// What a report here says of the index ([`LinesCoverage::index_differs`] and
/// [`LinesCoverage::staged`]).
#[derive(Default)]
struct From {
    index_differs: bool,
    staged: Option<bool>,
}

/// The report `name` (the first of `reports`) of the repository, judged for the lines of `path`
/// on `side`, which `ask` compares at commit `sha`.
fn here(
    repo: &Path,
    side: &Side,
    path: &str,
    (ask, sha): (&Ask, &str),
    (reports, name): (&[String], &str),
    from: &mut From,
) -> Result<Loaded, String> {
    // The report is parsed again only when its file changed.
    let read = report::read(repo, name)?;
    // A report of a staged tree is of exactly the index's content, whatever HEAD and the
    // working tree hold: it is current while the index holds that tree, and only then.
    from.staged = match (side, &read.tree) {
        (Side::Index, Some(tree)) => Some(index_holds(repo, tree)?),
        _ => None,
    };
    let freshness = match (from.staged, &read.tree) {
        (Some(holds), Some(tree)) => report::judge_staged(tree, holds),
        _ => {
            from.index_differs = *side == Side::Index && index_differs(repo, path)?;
            judged(repo, &read, reports, name, ask, sha)?
        }
    };
    Ok(Loaded {
        found: read.found(name, freshness),
        report: read.report,
    })
}

/// How far `read` (the report `name`, the first of `reports`) can be trusted for the lines of
/// `ask` at commit `sha`, by [`judge`]. Git is asked only what can change the verdict: when the
/// commit was made only matters without a `.sha`, and whether files were edited after the
/// report only when its `.sha` names HEAD.
fn judged(
    repo: &Path,
    read: &report::Read,
    reports: &[String],
    name: &str,
    ask: &Ask,
    sha: &str,
) -> Result<Freshness, String> {
    let committed = match read.recorded {
        None => committed_at(repo, sha)?,
        Some(_) => 0,
    };
    let edited = if *ask == Ask::WorkTree && read.names(sha) {
        let skip = report_files(reports, Some(name));
        let changed: Vec<String> = work_tree_files(repo, sha, &mut Vec::new())?
            .into_iter()
            .filter(|f| !f.deleted && !f.binary && !skip.contains(&f.path))
            .map(|f| f.path)
            .collect();
        let changed: Vec<&str> = changed.iter().map(String::as_str).collect();
        report::edited_after(repo, read.written, &changed)
    } else {
        None
    };
    Ok(judge(
        read.recorded.as_deref(),
        ask,
        sha,
        read.written,
        committed,
        edited,
    ))
}

/// Whether the index holds exactly the tree `tree` now: it names a tree here, and nothing
/// staged differs from it (nor is unresolved). Read-only: the index isn't refreshed or written.
fn index_holds(repo: &Path, tree: &str) -> Result<bool, String> {
    // Missing here (made elsewhere), or not a tree: what is staged can't be shown to be it.
    let is_tree =
        git::run(Some(repo), &["cat-file", "-t", tree]).is_ok_and(|kind| kind.trim() == "tree");
    if !is_tree {
        return Ok(false);
    }
    // Intent-to-add entries aren't in a tree written from the index (the staged test's), so
    // they aren't counted as staged here either.
    let out = git::run(
        Some(repo),
        &[
            "diff-index",
            "--cached",
            "--ita-invisible-in-index",
            "--name-only",
            "-z",
            tree,
            "--",
        ],
    )?;
    Ok(out.trim_matches('\0').trim().is_empty())
}

/// Whether the working tree's `path` differs from the index's.
fn index_differs(repo: &Path, path: &str) -> Result<bool, String> {
    let literal = format!(":(literal){path}");
    let out = git::run(
        Some(repo),
        &["diff", "--name-only", "-z", "--no-ext-diff", "--", &literal],
    )?;
    Ok(!out.trim_matches('\0').trim().is_empty())
}

/// Whether `rev` is a full commit id already (SHA-1 or SHA-256), which needs no resolving.
fn is_full_id(rev: &str) -> bool {
    matches!(rev.len(), 40 | 64) && rev.bytes().all(|b| b.is_ascii_hexdigit())
}
