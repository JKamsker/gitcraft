//! How a saved context stands against the repository now: whether its branch moved or is gone,
//! and whether each pinned path is still there at the branch's tip, was renamed since the
//! context was saved, or is missing. Read in the background, never on the UI thread.

use std::collections::HashMap;
use std::path::Path;

use super::store::Saved;
use crate::git;

/// Where the branch is, against where it was when the context was saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Branch {
    /// At the commit it was saved at.
    Unchanged,
    /// It moved: to `to`, `commits` new commits on top of where it was (none when its history
    /// was rewritten, or where it was isn't known).
    Moved { to: String, commits: Option<u64> },
    /// The branch is no longer there.
    Gone,
}

/// A pinned path at the branch's tip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Pin {
    /// In the tip: a file (`file`), or a folder or submodule.
    Committed { file: bool },
    /// Not in the tip, but in the worktree that has the branch checked out (not committed yet).
    Uncommitted,
    /// Not there; the branch renamed it to this path since the context was saved.
    Renamed(String),
    /// Not there, and not known to have been renamed.
    Missing,
    /// Not known: the branch is gone.
    Unknown,
}

/// A saved context against the repository now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Freshness {
    pub branch: Branch,
    /// The branch's tip now.
    pub tip: Option<String>,
    /// Each pin, in the context's order.
    pub pins: Vec<(String, Pin)>,
    /// Each pinned commit range, by how it was typed.
    pub ranges: Vec<(String, super::ranges::State)>,
}

/// The commit `refname` points at, none when it isn't there.
pub(super) fn tip(repo: &Path, refname: &str) -> Option<String> {
    let spec = format!("{refname}^{{commit}}");
    git::run(Some(repo), &["rev-parse", "--verify", "--quiet", &spec])
        .ok()
        .map(|out| out.trim().to_owned())
        .filter(|tip| !tip.is_empty())
}

/// How `saved` stands in the repository at `repo`. `worktree` is the folder of the worktree
/// that has the branch checked out, when this one does: a pinned file not committed yet is
/// there too.
pub(super) fn check(repo: &Path, saved: &Saved, worktree: Option<&Path>) -> Freshness {
    let now = tip(repo, &saved.refname);
    let Some(now) = now else {
        return Freshness {
            branch: Branch::Gone,
            tip: None,
            pins: (saved.task.pins.iter())
                .map(|p| (p.clone(), Pin::Unknown))
                .collect(),
            ranges: super::ranges::check(repo, &saved.task.ranges, None),
        };
    };
    let branch = match &saved.tip {
        Some(old) if *old == now => Branch::Unchanged,
        Some(old) => Branch::Moved {
            to: now.clone(),
            commits: new_commits(repo, old, &now),
        },
        None => Branch::Moved {
            to: now.clone(),
            commits: None,
        },
    };
    let present = present_at(repo, &now, &saved.task.pins);
    let missing = |p: &String| !present.contains_key(p);
    let renames = match (&branch, &saved.tip) {
        (Branch::Moved { .. }, Some(old)) if saved.task.pins.iter().any(missing) => {
            renames(repo, old, &now)
        }
        _ => HashMap::new(),
    };
    let pins = (saved.task.pins.iter())
        .map(|p| {
            let state = if let Some(kind) = present.get(p) {
                Pin::Committed {
                    file: kind == "blob",
                }
            } else if worktree.is_some_and(|w| w.join(p).exists()) {
                Pin::Uncommitted
            } else if let Some(to) = renames.get(p) {
                Pin::Renamed(to.clone())
            } else {
                Pin::Missing
            };
            (p.clone(), state)
        })
        .collect();
    Freshness {
        branch,
        ranges: super::ranges::check(repo, &saved.task.ranges, Some(&now)),
        tip: Some(now),
        pins,
    }
}

/// How many commits `to` has on top of `from`; none when `from` isn't one of its ancestors
/// (the history was rewritten) or isn't known here any more.
fn new_commits(repo: &Path, from: &str, to: &str) -> Option<u64> {
    git::run_ok_codes(Some(repo), &["merge-base", "--is-ancestor", from, to], &[0]).ok()?;
    let range = format!("{from}..{to}");
    let out = git::run(Some(repo), &["rev-list", "--count", &range]).ok()?;
    out.trim().parse().ok()
}

/// Those of `paths` that are in commit `tip`, with what they are there (`blob`, `tree`,
/// `commit` for a submodule).
fn present_at(repo: &Path, tip: &str, paths: &[String]) -> HashMap<String, String> {
    // Paths with a line break can't be asked this way; they were never valid pins.
    let asked: Vec<&String> = paths.iter().filter(|p| !p.contains('\n')).collect();
    if asked.is_empty() {
        return HashMap::new();
    }
    let input: String = asked.iter().map(|p| format!("{tip}:{p}\n")).collect();
    let Ok(out) = git::run_input(
        Some(repo),
        &["cat-file", "--batch-check=%(objecttype)"],
        &input,
    ) else {
        return HashMap::new();
    };
    asked
        .into_iter()
        .zip(out.lines())
        .filter(|(_, line)| !line.ends_with(" missing"))
        .map(|(p, line)| (p.clone(), line.trim().to_owned()))
        .collect()
}

/// The renames between `from` and `to`: old path to new.
fn renames(repo: &Path, from: &str, to: &str) -> HashMap<String, String> {
    let Ok(out) = git::run(
        Some(repo),
        &[
            "diff",
            "-z",
            "--name-status",
            "-M",
            "--no-ext-diff",
            from,
            to,
        ],
    ) else {
        return HashMap::new();
    };
    parse_renames(&out)
}

/// The renames in `git diff -z --name-status` output.
pub(super) fn parse_renames(out: &str) -> HashMap<String, String> {
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    let mut found = HashMap::new();
    while let Some(status) = fields.next() {
        let two = status.starts_with('R') || status.starts_with('C');
        let Some(old) = fields.next() else { break };
        if two {
            let Some(new) = fields.next() else { break };
            if status.starts_with('R') {
                found.insert(old.to_owned(), new.to_owned());
            }
        }
    }
    found
}
