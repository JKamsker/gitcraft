//! Saved contexts whose branch is no longer called what it was. A renamed branch keeps its
//! reflog, and Git notes the rename there whoever did it (this app, its undo, a terminal, an
//! agent), so a context follows its branch on that evidence alone. One whose branch is gone
//! without such a trace stays where it is and is offered in the window (see `leftovers`).

use std::collections::BTreeSet;
use std::path::Path;

use super::refname;
use super::store::{self, Saved};
use crate::git;

/// What a branch's reflog says about its name.
#[derive(Clone, Debug, PartialEq, Eq)]
enum What {
    /// It was called this (a full ref name) until then.
    RenamedFrom(String),
    /// It began as a copy of another branch, taking a copy of that one's reflog with it.
    Copied,
    Created,
}

/// An entry of the reflog of `branch` (as it is called now), `at` seconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    branch: String,
    at: i64,
    what: What,
}

/// Where a branch and its context are now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Followed {
    /// The full ref name the branch asked about has now.
    pub name: String,
    /// The contexts that were moved: from which ref name to which.
    pub moved: Vec<(String, String)>,
    /// The contexts whose branch is gone.
    pub leftovers: Vec<Saved>,
}

/// Moves every context in `folder` whose branch was renamed since it was saved to the branch's
/// new name (unless that one has a context already), and says what `name` is called now, being
/// known by that name `since` then. What can't be read or moved stays as it is: the contexts
/// are usable without it.
pub(super) fn follow(repo: &Path, folder: &Path, name: &str, since: i64) -> Followed {
    let mut followed = Followed {
        name: name.to_owned(),
        ..Followed::default()
    };
    let mut contexts = store::all(folder);
    let Ok(branches) = branches(repo) else {
        return followed;
    };
    if !contexts.is_empty() || !branches.contains(name) {
        let entries = entries(repo).unwrap_or_default();
        // Again while something moves: a context may have to wait for the one at its new name.
        for _ in 0..contexts.len() {
            if !move_renamed(folder, &mut contexts, &entries, &branches, &mut followed) {
                break;
            }
        }
        if !branches.contains(name)
            && followed.name == name
            && let Some((to, _)) = name_now(&entries, name, since, false)
        {
            followed.name = to;
        }
    }
    contexts.retain(|saved| !branches.contains(&saved.refname) && saved.refname != followed.name);
    contexts.sort_by_key(|saved| std::cmp::Reverse(saved.saved));
    followed.leftovers = contexts;
    followed
}

/// Moves those of `contexts` that can be to their branches' names now; whether any was.
fn move_renamed(
    folder: &Path,
    contexts: &mut [Saved],
    entries: &[Entry],
    branches: &BTreeSet<String>,
    followed: &mut Followed,
) -> bool {
    let before = followed.moved.len();
    for saved in contexts {
        let there = branches.contains(&saved.refname);
        let since = saved.renamed.unwrap_or(saved.saved);
        let Some((to, at)) = name_now(entries, &saved.refname, since, there) else {
            continue;
        };
        if let Ok(Some(moved)) = store::rename(folder, saved, &to, at) {
            if !there && saved.refname == followed.name {
                followed.name.clone_from(&to);
            }
            let from = std::mem::replace(saved, moved).refname;
            followed.moved.push((from, to));
        }
    }
    followed.moved.len() > before
}

/// What the branch called `name` at the time `since` is called now, and since when; none when it
/// wasn't renamed, or the reflogs don't say which branch it became. `there`: a branch of that
/// name exists (perhaps a new one, made after the rename).
fn name_now(entries: &[Entry], name: &str, since: i64, there: bool) -> Option<(String, i64)> {
    let branches: BTreeSet<&str> = entries.iter().map(|e| e.branch.as_str()).collect();
    // When the branch stopped being `name`, and when it got the name it has now.
    let renamed = |branch: &str| {
        let (mut left, mut got) = (None, None);
        // Newest first. What precedes a copy happened to the branch it was copied from.
        for entry in entries.iter().filter(|e| e.branch == branch) {
            match &entry.what {
                What::Copied => break,
                What::Created if entry.at > since => return None,
                What::Created => {}
                What::RenamedFrom(old) => {
                    got = got.or(Some(entry.at));
                    if old == name && entry.at >= since {
                        left = Some(entry.at);
                    }
                }
            }
        }
        Some((left?, branch.to_owned(), got?))
    };
    let mut found: Vec<(i64, String, i64)> = branches.into_iter().filter_map(renamed).collect();
    found.sort();
    let unsure = found.get(1).is_some_and(|other| other.0 == found[0].0);
    let (left, to, got) = found.into_iter().next()?;
    // In the very second `since`, the rename may have come first, and `name` be the new branch.
    (!unsure && to != name && !(there && left == since)).then_some((to, got))
}

/// The full names of the local branches, those checked out without a commit yet included.
fn branches(repo: &Path) -> Result<BTreeSet<String>, String> {
    let args = ["for-each-ref", "--format=%(refname)", "refs/heads"];
    let out = git::run(Some(repo), &args)?;
    let unborn = git::worktree_list(repo, None)?.into_iter();
    Ok((out.lines().map(str::to_owned))
        .chain(unborn.filter_map(|w| Some(refname(&w.branch?))))
        .collect())
}

/// What the local branches' reflogs say about their names, newest first for each branch.
fn entries(repo: &Path) -> Result<Vec<Entry>, String> {
    let out = git::run(
        Some(repo),
        &[
            "log",
            "--walk-reflogs",
            // Unlike `--branches`, this has the names listed in full.
            "--glob=refs/heads/",
            "--no-show-signature",
            "--date=unix",
            "--format=%gD%x00%gs",
            "--grep-reflog=^Branch: renamed ",
            "--grep-reflog=^Branch: copied ",
            "--grep-reflog=^branch: Created from ",
        ],
    )?;
    Ok(out.lines().filter_map(entry).collect())
}

/// One line of the reflogs' listing: `refs/heads/new@{seconds}`, NUL, the message.
fn entry(line: &str) -> Option<Entry> {
    let (selector, message) = line.split_once('\0')?;
    let (branch, at) = selector.strip_suffix('}')?.rsplit_once("@{")?;
    let what = if let Some(names) = message.strip_prefix("Branch: renamed ") {
        // A ref name has no spaces.
        What::RenamedFrom(names.split_once(" to ")?.0.to_owned())
    } else if message.starts_with("Branch: copied ") {
        What::Copied
    } else if message.starts_with("branch: Created from ") {
        What::Created
    } else {
        return None;
    };
    Some(Entry {
        branch: branch
            .starts_with("refs/heads/")
            .then(|| branch.to_owned())?,
        at: at.parse().ok()?,
        what,
    })
}
