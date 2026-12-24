//! A branch's task context (#173 item 12): the next step, the commands that reproduce or test
//! the problem, pinned paths and commit ranges and a link to the issue, kept per branch for every worktree of the
//! repository (see `store`), so that coming back to a branch picks the investigation up where
//! it was left. It is not part of Git's history. Opening it says whether the branch moved since
//! it was saved and which pinned paths are no longer there (see `check`).

mod act;
mod check;
mod jobs;
mod pins;
mod ranges;
#[cfg(test)]
mod ranges_tests;
mod run;
mod store;
#[cfg(test)]
mod tab_tests;
#[cfg(test)]
mod tests;
mod view;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(in crate::repo) use act::TaskAct;
use check::Freshness;
use store::{Problem, Saved, Task};

use crate::repo::RepoTab;

/// How long the switcher's list of next steps is kept before it is read again.
const INDEX_FOR: Duration = Duration::from_secs(60);

/// The tab's task context: its window, and the next steps the worktree switcher shows.
#[derive(Default)]
pub(in crate::repo) struct State {
    window: Option<Window>,
    /// The next step of each branch that has a context, by its full ref name.
    index: BTreeMap<String, String>,
    /// When the index was last read (or a read started), and for which folder.
    index_read: Option<(Instant, PathBuf)>,
    requests: u64,
}

impl State {
    /// The next step saved for the branch `branch` (short name), if it has a context.
    pub fn next_step(&self, branch: &str) -> Option<&str> {
        self.index.get(&refname(branch)).map(String::as_str)
    }
}

/// The window, on one branch.
struct Window {
    /// The branch's short name.
    branch: String,
    /// What is typed: saved with _Save_.
    draft: Draft,
    /// What was read, once it is.
    read: Option<Result<Read, String>>,
    /// The read or save under way, by its number.
    pending: Option<u64>,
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
    /// One command per line.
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

    fn task(&self) -> Task {
        let commands = (self.commands.lines())
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_owned)
            .take(store::MAX_ITEMS)
            .collect();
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
    saved: Result<Option<Saved>, Problem>,
    fresh: Option<Freshness>,
}

/// The full ref name of the local branch `branch`.
fn refname(branch: &str) -> String {
    format!("refs/heads/{branch}")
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
