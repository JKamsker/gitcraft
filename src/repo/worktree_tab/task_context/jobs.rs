//! The task context's background work: reading a branch's context and checking it against
//! the repository, saving and removing it, and reading the next steps the worktree switcher
//! shows. Answers to an earlier request than the window's latest are dropped.

use std::path::PathBuf;
use std::time::Instant;

use super::{Draft, INDEX_FOR, Read, Window, check, now, ranges, refname, store};
use crate::repo::RepoTab;

impl RepoTab {
    /// The worktree that has `branch` checked out, if one has.
    fn task_worktree(&self, branch: &str) -> Option<PathBuf> {
        (self.worktrees.iter())
            .find(|w| w.branch.as_deref() == Some(branch) && w.prunable.is_none() && !w.bare)
            .map(|w| w.path.clone())
            .or_else(|| (self.refs.current.as_deref() == Some(branch)).then(|| self.path.clone()))
    }

    /// Opens the window on `branch`, the one checked out when none is given, and reads it.
    pub(super) fn open_task_context(&mut self, branch: Option<String>, ctx: &egui::Context) {
        let Some(branch) = branch.or_else(|| self.refs.current.clone()) else {
            return;
        };
        let unavailable = crate::remote::is_remote(&self.path);
        self.task_context.window = Some(Window {
            branch,
            draft: Draft::default(),
            read: None,
            pending: None,
            said: None,
            new_pin: String::new(),
            new_range: String::new(),
            unavailable,
        });
        if !unavailable {
            self.read_task_context(true, ctx);
        }
    }

    /// Reads the window's context again and checks it against the repository; what is typed is
    /// replaced only when `replace_draft`.
    pub(super) fn read_task_context(&mut self, replace_draft: bool, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if window.unavailable {
            return;
        }
        let branch = window.branch.clone();
        let worktree = self.task_worktree(&branch);
        let repo = self.path.clone();
        self.task_context.requests += 1;
        let request = self.task_context.requests;
        if let Some(window) = &mut self.task_context.window {
            window.pending = Some(request);
        }
        self.then(
            ctx,
            move || {
                let folder = store::folder(&repo)?;
                let saved = store::load(&folder, &refname(&branch));
                let fresh = match &saved {
                    Ok(Some(saved)) => Some(check::check(&repo, saved, worktree.as_deref())),
                    _ => None,
                };
                Ok(Read { saved, fresh })
            },
            move |tab, read: Result<Read, String>, _| {
                let Some(window) = &mut tab.task_context.window else {
                    return;
                };
                if window.pending != Some(request) {
                    return;
                }
                window.pending = None;
                if replace_draft
                    && let Ok(Read {
                        saved: Ok(saved), ..
                    }) = &read
                {
                    window.draft = saved
                        .as_ref()
                        .map_or_else(Draft::default, |s| Draft::of(&s.task));
                }
                window.read = Some(read);
            },
        );
    }

    /// Saves what the window holds (removes the context when it holds nothing).
    pub(super) fn save_task_context(&mut self, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if window.pending.is_some() || window.unavailable {
            return;
        }
        let branch = window.branch.clone();
        let mut task = window.draft.task();
        // A range typed and not pinned yet is meant too. It stays in its field, and what is
        // pinned as it is, until it is saved: its names may be wrong.
        let typed = (ranges::Range::typed(&window.new_range))
            .filter(|range| ranges::pin(&mut task.ranges, range.clone()));
        let repo = self.path.clone();
        let here = self.path.clone();
        self.write_task_context(ctx, "task-context-saved", typed, move || {
            let folder = store::folder(&repo)?;
            let name = refname(&branch);
            let tip = check::tip(&repo, &name);
            ranges::resolve(&repo, &name, tip.as_deref(), &mut task.ranges)?;
            let ranges = task.ranges.clone();
            store::save(&folder, &name, tip, &here, task, now()).map(|_| ranges)
        });
    }

    /// Removes the window's context.
    pub(super) fn delete_task_context(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.task_context.window else {
            return;
        };
        if window.pending.is_some() || window.unavailable {
            return;
        }
        window.draft = Draft::default();
        window.new_range.clear();
        let branch = window.branch.clone();
        let repo = self.path.clone();
        self.write_task_context(ctx, "task-context-removed", None, move || {
            store::delete(&store::folder(&repo)?, &refname(&branch)).map(|()| Vec::new())
        });
    }

    /// Runs `write` in the background, which answers the ranges it saved (the one still `typed`
    /// in its field too), then says how it went (`done` when it did), reads the context again
    /// and lets the switcher's list be read again.
    fn write_task_context(
        &mut self,
        ctx: &egui::Context,
        done: &'static str,
        typed: Option<ranges::Range>,
        write: impl FnOnce() -> Result<Vec<ranges::Range>, String> + Send + 'static,
    ) {
        self.task_context.requests += 1;
        let request = self.task_context.requests;
        if let Some(window) = &mut self.task_context.window {
            window.pending = Some(request);
        }
        self.then(ctx, write, move |tab, result, ctx| {
            tab.task_context.index_read = None;
            let Some(window) = &mut tab.task_context.window else {
                return;
            };
            if window.pending != Some(request) {
                return;
            }
            window.pending = None;
            window.said = Some(match result {
                Ok(saved) => {
                    ranges::adopt(&mut window.draft.ranges, &saved);
                    window.typed_was_saved(typed, saved);
                    (crate::i18n::text(done).to_owned(), false)
                }
                Err(e) => (e, true),
            });
            tab.read_task_context(false, ctx);
        });
    }

    /// Reads the next steps the switcher shows when they are due: while the repository has
    /// worktrees to switch between, at most once a minute.
    pub(super) fn refresh_task_index(&mut self, ctx: &egui::Context) {
        let linked = self.worktrees.iter().filter(|w| !w.bare).count() > 1;
        if !linked || crate::remote::is_remote(&self.path) {
            return;
        }
        let key = self.repo_key().to_path_buf();
        let fresh = (self.task_context.index_read.as_ref())
            .is_some_and(|(at, read)| *read == key && at.elapsed() < INDEX_FOR);
        if fresh {
            return;
        }
        self.task_context.index_read = Some((Instant::now(), key.clone()));
        let repo = self.path.clone();
        self.then(
            ctx,
            move || store::folder(&repo).map(|folder| store::list(&folder)),
            move |tab, index, _| {
                let same = (tab.task_context.index_read.as_ref()).is_some_and(|(_, k)| *k == key);
                if let (true, Ok(index)) = (same, index) {
                    tab.task_context.index = index;
                }
            },
        );
    }
}
