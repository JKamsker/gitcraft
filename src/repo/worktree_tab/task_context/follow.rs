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

/// The reflogs of this many branches are read by one `git log`.
const AT_ONCE: usize = 100;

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
    /// The contexts whose branch is gone, but for the one of the branch asked about.
    pub leftovers: Vec<Saved>,
    /// How many files hold a context that can't be read: they stay as they are.
    pub unreadable: usize,
    /// Whether the branch asked about is gone.
    pub gone: bool,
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
    let born = born(repo)?;
    let logs = Logs::read(repo, &born)?;
    let branches: BTreeSet<String> = born.into_iter().chain(checked_out(repo)?).collect();
    let mut followed = Followed {
        name: name.to_owned(),
        since,
        unreadable,
        ..Followed::default()
    };
    if let Some((to, at)) = logs.name_now(name, since, branches.contains(name))? {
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
            let Some((to, at)) = logs.name_now(&saved.refname, since, there)? else {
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
    // What a move that was cut short left behind: the same save, at a branch that is there.
    let (there, mut contexts): (Vec<Saved>, Vec<Saved>) =
        (contexts.into_iter()).partition(|saved| branches.contains(&saved.refname));
    for saved in &contexts {
        if there.iter().any(|other| other.is_same_save(saved)) {
            store::delete(folder, &saved.refname)?;
        }
    }
    contexts.retain(|saved| {
        saved.refname != followed.name && !there.iter().any(|other| other.is_same_save(saved))
    });
    followed.leftovers = contexts;
    followed.gone = !branches.contains(&followed.name);
    Ok(followed)
}

/// The renames and copies in the branches' reflogs, newest first, by the branch's full name.
struct Logs<'a> {
    repo: &'a Path,
    entries: BTreeMap<String, Vec<Entry>>,
}

impl Logs<'_> {
    /// Of `branches` (full names). Git compares each entry it reads with every ref it was
    /// given, so a repository with thousands of branches is read some at a time.
    fn read<'a>(repo: &'a Path, branches: &[String]) -> Result<Logs<'a>, String> {
        let mut entries: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
        for some in branches.chunks(AT_ONCE) {
            let mut args = vec![
                "log",
                "--walk-reflogs",
                "--no-show-signature",
                "--date=unix",
                "--format=%gD%x00%gs",
                "--basic-regexp",
                "--grep-reflog=^Branch: renamed ",
                "--grep-reflog=^Branch: copied ",
            ];
            args.extend(some.iter().map(String::as_str));
            args.push("--");
            let out = git::run(Some(repo), &args)?;
            for (branch, entry) in out.lines().filter_map(entry) {
                entries.entry(branch).or_default().push(entry);
            }
        }
        Ok(Logs { repo, entries })
    }

    /// What the branch called `name` at the time `since` is called now, and since when: the
    /// second after the rename, as another rename in that very second may precede it. None
    /// when it wasn't renamed, or the reflogs don't say for certain which branch it became.
    /// `there`: a branch of that name exists (perhaps a new one, made after the rename).
    fn name_now(
        &self,
        name: &str,
        since: i64,
        there: bool,
    ) -> Result<Option<(String, i64)>, String> {
        let mut found = Vec::new();
        for (branch, entries) in &self.entries {
            if was_called(entries, name, since, there) && self.reaches(branch, entries, since)? {
                found.push((branch, entries));
            }
        }
        let [(to, entries)] = found[..] else {
            return Ok(None);
        };
        let renamed = entries.first().map(|e| e.at + 1);
        Ok(renamed.filter(|_| to != name).map(|at| (to.clone(), at)))
    }

    /// Whether the reflog of `branch` still holds `entries` and begins no later than `since`,
    /// both by one read: another branch may have been renamed over it meanwhile.
    fn reaches(&self, branch: &str, entries: &[Entry], since: i64) -> Result<bool, String> {
        let reflog = reflog(self.repo, branch)?;
        let now = reflog.lines().filter_map(entry).map(|(_, entry)| entry);
        Ok(now.eq(entries.iter().cloned()) && began(&reflog).is_some_and(|at| at <= since))
    }
}

/// When the reflog of `branch` begins, if it has one. A branch without an entry from before a
/// context was saved may have been made after, however that was done (or its reflog expired).
pub(super) fn oldest(repo: &Path, branch: &str) -> Option<i64> {
    began(&reflog(repo, branch).ok()?)
}

/// The whole reflog of `branch`, newest first, a line for each entry (see [`entry`]).
fn reflog(repo: &Path, branch: &str) -> Result<String, String> {
    let args = [
        "log",
        "--walk-reflogs",
        "--no-show-signature",
        "--date=unix",
        "--format=%gD%x00%gs",
        branch,
        "--",
    ];
    git::run(Some(repo), &args)
}

/// When the last of a reflog's lines is of.
fn began(reflog: &str) -> Option<i64> {
    let (name, _) = reflog.lines().last()?.split_once('\0')?;
    selector(name).map(|(_, at)| at)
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

/// The full names of the local branches that have a commit.
fn born(repo: &Path) -> Result<Vec<String>, String> {
    let args = ["for-each-ref", "--format=%(refname)", "refs/heads"];
    let out = git::run(Some(repo), &args)?;
    Ok(out.lines().map(str::to_owned).collect())
}

/// The full names of the branches checked out, those without a commit yet included.
fn checked_out(repo: &Path) -> Result<Vec<String>, String> {
    let worktrees = git::worktree_list(repo, None)?.into_iter();
    Ok(worktrees
        .filter_map(|w| Some(refname(&w.branch?)))
        .collect())
}

/// One line of a reflog's listing (the selector, NUL, the message), if it is of a rename or copy.
fn entry(line: &str) -> Option<(String, Entry)> {
    let (name, message) = line.split_once('\0')?;
    let (branch, at) = selector(name)?;
    let what = if let Some(names) = message.strip_prefix("Branch: renamed ") {
        // A ref name has no spaces.
        What::RenamedFrom(names.split_once(" to ")?.0.to_owned())
    } else if message.starts_with("Branch: copied ") {
        What::Copied
    } else {
        return None;
    };
    Some((branch.to_owned(), Entry { at, what }))
}

/// `refs/heads/new@{seconds}`, taken apart.
fn selector(text: &str) -> Option<(&str, i64)> {
    let (branch, at) = text.trim_end().strip_suffix('}')?.rsplit_once("@{")?;
    Some((branch, at.parse().ok()?))
}
