//! Saved contexts whose branch is no longer called what it was. A renamed branch keeps its
//! reflog, and Git notes the rename there whoever did it (this app, its undo, a terminal, an
//! agent), so a context follows its branch on that evidence alone: the branch must have been
//! there when the context was saved, under the name it was saved for. Whatever is less certain
//! stays where it is: a context whose branch is gone is offered in the window (see
//! `leftovers`), one that can't move because the new name has its own is reported.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::held::Held;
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
}

/// An entry of a branch's reflog, `at` seconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    at: i64,
    what: What,
}

/// Where a branch and the contexts are now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Followed {
    /// The full ref name the branch asked about has now.
    pub name: String,
    /// Since when it is known to have it: what it was asked with, or right after it was renamed.
    pub since: i64,
    /// The contexts that were moved: from which ref name to which.
    pub moved: Vec<(String, String)>,
    /// Those that couldn't be: the branch's new name has a context of its own.
    pub blocked: Vec<(String, String)>,
    /// The contexts whose branch is gone.
    pub leftovers: Vec<Saved>,
    /// How many files hold a context that can't be read: they stay as they are.
    pub unreadable: usize,
}

/// Moves every context in `folder` whose branch was renamed since it was saved to the branch's
/// new name (unless that one has a context already), and says what the branch that was called
/// `name` at the time `since` is called now. An error when the branches or their reflogs can't
/// be read: then nothing is known, and nothing moved.
pub(super) fn follow(
    repo: &Path,
    folder: &Path,
    name: &str,
    since: i64,
    _held: &Held,
) -> Result<Followed, String> {
    let (mut contexts, unreadable) = store::all(folder, usize::MAX)?;
    let branches = branches(repo)?;
    let logs = Logs::read(repo)?;
    let mut followed = Followed {
        name: name.to_owned(),
        since,
        unreadable,
        ..Followed::default()
    };
    if let Some((to, at)) = logs.name_now(name, since, branches.contains(name)) {
        (followed.name, followed.since) = (to, at);
    }
    // The latest saved first, should two be of the same branch.
    contexts.sort_by_key(|saved| std::cmp::Reverse(saved.saved));
    // Again while something moves: a context may have to wait for the one at its new name.
    for _ in 0..=contexts.len() {
        let before = followed.moved.len();
        followed.blocked.clear();
        for saved in &mut contexts {
            let since = saved.renamed.unwrap_or(saved.saved);
            let there = branches.contains(&saved.refname);
            let Some((to, at)) = logs.name_now(&saved.refname, since, there) else {
                continue;
            };
            let from = saved.refname.clone();
            if let Some(moved) = store::rename(folder, saved, &to, at)? {
                *saved = moved;
                followed.moved.push((from, to));
            } else {
                followed.blocked.push((from, to));
            }
        }
        if followed.moved.len() == before {
            break;
        }
    }
    contexts.retain(|saved| !branches.contains(&saved.refname) && saved.refname != followed.name);
    followed.leftovers = contexts;
    Ok(followed)
}

/// The renames and copies in the branches' reflogs, newest first, by the branch's full name.
struct Logs<'a> {
    repo: &'a Path,
    entries: BTreeMap<String, Vec<Entry>>,
}

impl Logs<'_> {
    fn read(repo: &Path) -> Result<Logs<'_>, String> {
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
                "--basic-regexp",
                "--grep-reflog=^Branch: renamed ",
                "--grep-reflog=^Branch: copied ",
            ],
        )?;
        let mut entries: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for (branch, entry) in out.lines().filter_map(entry) {
            entries.entry(branch).or_default().push(entry);
        }
        Ok(Logs { repo, entries })
    }

    /// What the branch called `name` at the time `since` is called now, and since when: the
    /// second after the rename, as another rename in that very second may precede it. None
    /// when it wasn't renamed, or the reflogs don't say for certain which branch it became.
    /// `there`: a branch of that name exists (perhaps a new one, made after the rename).
    fn name_now(&self, name: &str, since: i64, there: bool) -> Option<(String, i64)> {
        let mut found = (self.entries.iter())
            .filter(|(_, entries)| was_called(entries, name, since, there))
            .filter(|(branch, _)| self.oldest(branch).is_some_and(|at| at <= since));
        let (to, entries) = found.next()?;
        let renamed = entries.first()?.at + 1;
        (found.next().is_none() && to != name).then(|| (to.clone(), renamed))
    }

    /// When the oldest entry `branch` has is of. A branch without one from before a context was
    /// saved may have been made after, however that was done (or its reflog has expired).
    fn oldest(&self, branch: &str) -> Option<i64> {
        let args = [
            "log",
            "--walk-reflogs",
            "--no-show-signature",
            "--date=unix",
            "--format=%gD",
            branch,
            "--",
        ];
        let out = git::run(Some(self.repo), &args).ok()?;
        out.lines().last().and_then(selector).map(|(_, at)| at)
    }
}

/// Whether the branch with these entries was called `name` at the time `since`, and renamed
/// after. Times are whole seconds: of the renames in that very second, any may have come after.
/// Not so when a branch of that name is `there` now: it may be the one meant.
fn was_called(entries: &[Entry], name: &str, since: i64, there: bool) -> bool {
    let mut later = Vec::new();
    for entry in entries.iter().take_while(|e| e.at >= since) {
        match &entry.what {
            What::RenamedFrom(old) => later.push((entry.at, old)),
            // Until then it was no branch of its own.
            What::Copied if entry.at > since => return false,
            What::Copied => break,
        }
    }
    // From the oldest on: those of that second, and the first one after it.
    for (at, old) in later.into_iter().rev() {
        if old == name && (at > since || !there) {
            return true;
        }
        if at > since {
            break;
        }
    }
    false
}

/// The full names of the local branches, those checked out without a commit yet included.
pub(super) fn branches(repo: &Path) -> Result<BTreeSet<String>, String> {
    let args = ["for-each-ref", "--format=%(refname)", "refs/heads"];
    let out = git::run(Some(repo), &args)?;
    let checked_out = git::worktree_list(repo, None)?.into_iter();
    Ok((out.lines().map(str::to_owned))
        .chain(checked_out.filter_map(|w| Some(refname(&w.branch?))))
        .collect())
}

/// One line of the reflogs' listing: the selector, NUL, the message.
fn entry(line: &str) -> Option<(String, Entry)> {
    let (name, message) = line.split_once('\0')?;
    let (branch, at) = selector(name)?;
    let what = match message.strip_prefix("Branch: renamed ") {
        // A ref name has no spaces.
        Some(names) => What::RenamedFrom(names.split_once(" to ")?.0.to_owned()),
        None => What::Copied,
    };
    Some((branch.to_owned(), Entry { at, what }))
}

/// `refs/heads/new@{seconds}`, taken apart.
fn selector(text: &str) -> Option<(&str, i64)> {
    let (branch, at) = text.trim_end().strip_suffix('}')?.rsplit_once("@{")?;
    Some((branch, at.parse().ok()?))
}
