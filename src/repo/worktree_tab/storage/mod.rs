//! _Worktree storage_ (#173 item 5): giving back the space of worktrees not worked in. Each
//! linked worktree can be looked at, its build output deleted, and, when clean, hibernated:
//! put away whole and brought back later. The branch's saved next step (see `task_context`)
//! is shown with it, so that a hibernated worktree still says what it was for. The engines
//! are `git::worktree_cleanup::{build_output, hibernation}`; nothing is done unasked.

mod act;
mod jobs;
#[cfg(test)]
mod tests;
mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(in crate::repo) use act::StorageAct;

use crate::git::worktree_cleanup::{build_output, hibernation};
use crate::repo::{Action, RepoTab};

/// The tab's _Worktree storage_ window.
#[derive(Default)]
pub(in crate::repo) struct State {
    window: Option<Window>,
    requests: u64,
}

#[derive(Default)]
struct Window {
    /// The worktree it was opened on: shown first.
    first: Option<PathBuf>,
    seen: HashMap<PathBuf, Seen>,
    hibernated: Option<Result<Vec<hibernation::Listed>, String>>,
    /// The latest reading of these under way, by its number: until it is in, `hibernated` is
    /// how they were before.
    listing: Option<u64>,
    /// Something is being deleted, put away or brought back.
    running: bool,
    /// What the last of these said, and whether it failed.
    said: Option<(String, bool)>,
    /// The hibernated worktree a step that can't be undone was asked of once.
    armed: Option<(String, Final)>,
    /// Why there is nothing to show: the repository is on another machine.
    unavailable: bool,
}

/// A worktree looked at.
#[derive(Default)]
struct Seen {
    /// The look under way, by its number.
    pending: Option<u64>,
    found: Option<Result<Found, String>>,
    /// What is agreed to, of what was found.
    delete_build: bool,
    hibernate: bool,
}

struct Found {
    build: build_output::Plan,
    hibernation: hibernation::Look,
}

/// A step on a hibernated worktree that can't be undone, asked for twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Final {
    Purge,
    Forget,
}

impl RepoTab {
    /// Whether the window is open: it shows the next steps of branches no worktree has.
    pub(super) fn worktree_storage_open(&self) -> bool {
        self.worktree_storage.window.is_some()
    }

    /// Whether something is being deleted, put away or brought back.
    pub(super) fn worktree_storage_runs(&self) -> bool {
        (self.worktree_storage.window.as_ref()).is_some_and(|w| w.running)
    }

    /// Whether something is being read for it: a tab that sleeps meanwhile would lose the answer.
    pub(in crate::repo) fn worktree_storage_reads(&self) -> bool {
        (self.worktree_storage.window.as_ref())
            .is_some_and(|w| w.listing.is_some() || w.seen.values().any(|s| s.pending.is_some()))
    }

    /// The palette's entry.
    pub(in crate::repo) fn worktree_storage_palette_item(&self) -> (String, String, Action) {
        (
            crate::i18n::text("worktree-storage-palette").to_owned(),
            crate::i18n::text("worktree-storage-palette-hint").to_owned(),
            Action::WorktreeStorage(StorageAct::Open(None)),
        )
    }

    /// _Storage…_ in a linked worktree's menu.
    pub(in crate::repo) fn worktree_storage_menu_item(
        ui: &mut egui::Ui,
        acts: &mut Vec<Action>,
        path: &Path,
    ) {
        let item = crate::menu_item::MenuItem::new(crate::i18n::text("worktree-storage-menu"))
            .icon("archive")
            .show(ui);
        if item
            .on_hover_text(crate::i18n::text("worktree-storage-menu-tip"))
            .clicked()
        {
            acts.push(Action::WorktreeStorage(StorageAct::Open(Some(
                path.to_owned(),
            ))));
        }
    }

    /// Asks for the window on the worktree at `path` (from the constellation).
    pub(in crate::repo) fn ask_worktree_storage(&mut self, path: PathBuf) {
        self.queue(Action::WorktreeStorage(StorageAct::Open(Some(path))));
    }
}
