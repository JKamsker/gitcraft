//! A branch's task context (#173 item 12): the next step, the commands that reproduce or test
//! the problem, pinned paths and commit ranges and a link to the issue, kept per branch for
//! every worktree of the repository (see `store`), so that coming back to a branch picks the
//! investigation up where it was left. It is not part of Git's history. Opening it says whether
//! the branch moved since it was saved and which pinned paths are no longer there (see
//! `check`). It follows the branch when that is renamed (see `follow`); one whose branch is gone
//! can be moved to another branch or removed (see `leftovers`).

mod act;
mod check;
mod follow;
#[cfg(test)]
mod follow_tests;
mod held;
mod jobs;
mod left;
#[cfg(test)]
mod left_tests;
mod leftovers;
#[cfg(test)]
mod leftovers_tests;
mod pins;
mod ranges;
#[cfg(test)]
mod ranges_tests;
#[cfg(test)]
mod ranges_writes_tests;
mod run;
#[cfg(all(test, unix))]
mod run_tests;
mod store;
#[cfg(test)]
mod tab_tests;
#[cfg(test)]
mod tests;
mod view;
mod writes;
#[cfg(test)]
mod writes_tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(in crate::repo) use act::TaskAct;
use check::Freshness;
use follow::Followed;
use store::{Problem, Saved, Task};

use crate::repo::RepoTab;

/// How long the switcher's list of next steps is kept before it is read again.
const INDEX_FOR: Duration = Duration::from_secs(60);

/// The tab's task context: its window, and the next steps the worktree switcher shows.
#[derive(Default)]
pub(in crate::repo) struct State {
    window: Option<Window>,
    /// Windows left while their save was under way, until it is done (see `left`).
    left: Vec<Window>,
    /// The next step of each branch that has a context, by its full ref name.
    index: BTreeMap<String, String>,
    /// When the index was last read (or a read started), and for which folder.
    index_read: Option<(Instant, PathBuf)>,
    /// The local branches when contexts were last found whose branch isn't among them, and the
    /// names those have: until either changes, there is no rename to look for.
    index_settled: Option<Settled>,
    requests: u64,
}

/// The full ref names of the local branches, and those the contexts are kept under.
type Settled = (BTreeSet<String>, BTreeSet<String>);

impl State {
    /// The next step saved for the branch `branch` (short name), if it has a context.
    pub fn next_step(&self, branch: &str) -> Option<&str> {
        self.index.get(&refname(branch)).map(String::as_str)
    }

    /// Whether something is being read or written: a tab that sleeps meanwhile would lose the
    /// answer.
    pub fn busy(&self) -> bool {
        (self.window.iter().chain(&self.left)).any(|w| w.pending.is_some())
    }
}

/// The window, on one branch.
struct Window {
    /// The branch's short name.
    branch: String,
    /// Since when the branch is known by that name (seconds since the epoch): a later rename
    /// is followed.
    since: i64,
    /// The branch checked out when it was last read. Another since may be this one, renamed.
    checked_out: Option<String>,
    /// What it was called before it was renamed with the window open.
    was: Option<String>,
    /// What is typed: saved with _Save_.
    draft: Draft,
    /// What was saved when `draft` was last filled in from it, or the user was told what is:
    /// anything else that is there by the time of a save isn't replaced unseen.
    base: Stored,
    /// What was read, once it is.
    read: Option<Result<Read, String>>,
    /// The read or save under way, by its number.
    pending: Option<u64>,
    /// Whether that is a save.
    saving: bool,
    /// What the last save or removal said, and whether it failed.
    said: Option<(String, bool)>,
    /// A path being typed to pin.
    new_pin: String,
    /// A commit range being typed to pin.
    new_range: String,
    /// Why this repository has no task contexts (it is on another machine).
    unavailable: bool,
}

/// What is being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Draft {
    next_step: String,
    /// One command per line (see `run::commands`).
    commands: String,
    pins: Vec<String>,
    ranges: Vec<ranges::Range>,
    issue: String,
}

impl Draft {
    fn of(task: &Task) -> Draft {
        Draft {
            next_step: task.next_step.clone(),
            commands: task.commands.join("\n"),
            pins: task.pins.clone(),
            ranges: task.ranges.clone(),
            issue: task.issue.clone(),
        }
    }

    /// Of what is saved; empty when that is nothing, or can't be read.
    fn of_stored(stored: &Stored) -> Draft {
        match stored {
            Ok(Some(saved)) => Draft::of(&saved.task),
            _ => Draft::default(),
        }
    }

    fn task(&self) -> Task {
        let mut commands = run::commands(&self.commands);
        commands.truncate(store::MAX_ITEMS);
        let mut pins: Vec<String> = Vec::new();
        for pin in self.pins.iter().filter_map(|p| store::pin(p)) {
            if !pins.contains(&pin) && pins.len() < store::MAX_ITEMS {
                pins.push(pin);
            }
        }
        Task {
            next_step: self.next_step.trim().to_owned(),
            commands,
            pins,
            ranges: ranges::tidy(&self.ranges),
            issue: self.issue.trim().to_owned(),
        }
    }
}

/// What a read found: the saved context (or why it can't be read) and how it stands now.
struct Read {
    saved: Stored,
    fresh: Option<Freshness>,
    /// The branch's name now, and the contexts whose branch is gone; or why the branches'
    /// renames aren't known.
    followed: Result<Followed, String>,
}

/// What is saved for a branch, if anything, or why it can't be read.
type Stored = Result<Option<Saved>, Problem>;

/// Whether `a` and `b` are the same save, perhaps moved to another name in between.
fn same_save(a: &Stored, b: &Stored) -> bool {
    match (a, b) {
        (Ok(Some(a)), Ok(Some(b))) => a.is_same_save(b),
        _ => a == b,
    }
}

impl Window {
    /// Whether nothing was typed since the draft was filled in.
    fn untouched(&self) -> bool {
        self.draft.task() == Draft::of_stored(&self.base).task()
            && self.new_pin.trim().is_empty()
            && self.new_range.trim().is_empty()
    }

    /// Whether a save of it is under way.
    fn saves(&self) -> bool {
        self.saving && self.pending.is_some()
    }

    /// What is saved for the branch when that is another context than the one the fields go
    /// back to: a save is refused first.
    fn differs(&self) -> Option<&Saved> {
        let saved = &self.read.as_ref()?.as_ref().ok()?.saved;
        let other = !same_save(&self.base, saved);
        saved.as_ref().ok()?.as_ref().filter(|_| other)
    }

    /// Goes along with the branch when it was renamed.
    fn known_as(&mut self, followed: &Followed) {
        let name = short_name(&followed.name);
        if name != self.branch {
            self.was = Some(std::mem::replace(&mut self.branch, name.to_owned()));
        }
        self.since = followed.since;
    }

    /// Takes in what is saved now: shown when nothing was typed; what was typed stays. So does
    /// what is shown when nothing readable is there instead: it may be the last copy.
    fn take_in(&mut self, stored: &Stored) {
        let shown = matches!(stored, Ok(Some(_))) || self.draft.task().is_empty();
        if self.untouched() && shown {
            let draft = Draft::of_stored(stored);
            if draft.task() != self.draft.task() {
                self.draft = draft;
            }
            self.base = stored.clone();
        } else if same_save(&self.base, stored) {
            self.base = stored.clone();
        }
    }
}

/// The full ref name of the local branch `branch`.
fn refname(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

/// The short name of the local branch `refname`.
fn short_name(refname: &str) -> &str {
    refname.strip_prefix("refs/heads/").unwrap_or(refname)
}

/// Seconds since the epoch.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl RepoTab {
    /// What the worktree switcher's rows show: the next step of `branch`, if it has a context.
    pub(in crate::repo::worktree_tab) fn task_next_step(&self, branch: &str) -> Option<&str> {
        self.task_context.next_step(branch)
    }

    /// Whether the switcher offers the task context of the branch checked out.
    pub(in crate::repo::worktree_tab) fn task_context_offered(&self) -> bool {
        self.refs.current.is_some()
    }

    /// The palette's entry: the task context of the branch checked out.
    pub(in crate::repo) fn task_context_palette_item(
        &self,
    ) -> Option<(String, String, crate::repo::Action)> {
        self.refs.current.as_ref()?;
        Some((
            crate::i18n::text("task-context-palette").to_owned(),
            crate::i18n::text("task-context-palette-hint").to_owned(),
            crate::repo::Action::TaskContext(TaskAct::Open(None)),
        ))
    }

    /// Asks for the task context of the branch checked out (from the worktree switcher).
    pub(crate) fn ask_task_context(&mut self) {
        self.queue(crate::repo::Action::TaskContext(TaskAct::Open(None)));
    }
}
