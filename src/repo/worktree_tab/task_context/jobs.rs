//! The task context's background work: reading a branch's context and checking it against
//! the repository, saving and removing it, and reading the next steps the worktree switcher
//! shows. Reading and saving first let the contexts follow the branches renamed meanwhile.
//! Answers to an earlier request than the window's latest are dropped.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::{Draft, INDEX_FOR, Read, Window, check, follow, now, refname, short_name, store};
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
            opened: now(),
            draft: Draft::default(),
            read: None,
            pending: None,
            said: None,
            new_pin: String::new(),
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
        let (branch, opened) = (window.branch.clone(), window.opened);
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
                let followed = follow::follow(&repo, &folder, &refname(&branch), opened);
                let saved = store::load(&folder, &followed.name);
                let fresh = match &saved {
                    Ok(Some(saved)) => Some(check::check(&repo, saved, worktree.as_deref())),
                    _ => None,
                };
                Ok(Read {
                    saved,
                    fresh,
                    followed,
                })
            },
            move |tab, read: Result<Read, String>, _| {
                let Some(window) = &mut tab.task_context.window else {
                    return;
                };
                if window.pending != Some(request) {
                    return;
                }
                window.pending = None;
                if let Ok(Read { followed, .. }) = &read {
                    window.branch = short_name(&followed.name).to_owned();
                    if !followed.moved.is_empty() {
                        tab.task_context.index_read = None;
                    }
                }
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
        let (name, opened) = (refname(&window.branch), window.opened);
        let task = window.draft.task();
        let repo = self.path.clone();
        let here = self.path.clone();
        self.write_task_context(ctx, "task-context-saved", false, move || {
            let folder = store::folder(&repo)?;
            // The branch may have been renamed while the window was open.
            let now_at = follow::follow(&repo, &folder, &name, opened);
            let came_along = now_at.moved.contains(&(name.clone(), now_at.name.clone()));
            if now_at.name != name && !came_along && store::load(&folder, &now_at.name) != Ok(None)
            {
                // Shown by the read that follows; saving again then replaces it knowingly.
                return Err(crate::i18n::message(
                    "task-context-save-renamed",
                    &[("branch", short_name(&now_at.name).to_owned().into())],
                ));
            }
            let name = now_at.name;
            let tip = check::tip(&repo, &name);
            store::save(&folder, &name, tip, &here, task, now())?;
            Ok(name)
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
        let name = refname(&window.branch);
        let repo = self.path.clone();
        self.write_task_context(ctx, "task-context-removed", false, move || {
            store::delete(&store::folder(&repo)?, &name)?;
            Ok(name)
        });
    }

    /// Makes the context of `from`, a branch that is gone, the one of the window's branch.
    pub(super) fn adopt_task_context(&mut self, from: String, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if !window.adopts() {
            return;
        }
        let name = refname(&window.branch);
        let repo = self.path.clone();
        self.write_task_context(ctx, "task-context-adopted", true, move || {
            let folder = store::folder(&repo)?;
            still_gone(&repo, &from)?;
            let gone = || crate::i18n::text("task-context-leftover-gone").to_owned();
            let saved = store::load(&folder, &from)
                .ok()
                .flatten()
                .ok_or_else(gone)?;
            match store::rename(&folder, &saved, &name, now())? {
                Some(_) => Ok(name),
                None => Err(crate::i18n::text("task-context-adopt-occupied").to_owned()),
            }
        });
    }

    /// Removes the context of `from`, a branch that is gone.
    pub(super) fn discard_task_context(&mut self, from: String, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if window.pending.is_some() || window.unavailable {
            return;
        }
        let name = refname(&window.branch);
        let repo = self.path.clone();
        self.write_task_context(ctx, "task-context-removed", false, move || {
            still_gone(&repo, &from)?;
            store::delete(&store::folder(&repo)?, &from)?;
            Ok(name)
        });
    }

    /// Runs `write` in the background, then says how it went (`done` when it did), reads the
    /// context again and lets the switcher's list be read again. `write` answers with the full
    /// ref name the window's branch has now; `replace_draft`: what is typed becomes what is
    /// saved then.
    fn write_task_context(
        &mut self,
        ctx: &egui::Context,
        done: &'static str,
        replace_draft: bool,
        write: impl FnOnce() -> Result<String, String> + Send + 'static,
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
            let replace_draft = replace_draft && result.is_ok();
            window.said = Some(match result {
                Ok(name) => {
                    window.branch = short_name(&name).to_owned();
                    (crate::i18n::text(done).to_owned(), false)
                }
                Err(e) => (e, true),
            });
            tab.read_task_context(replace_draft, ctx);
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
        let known: BTreeSet<String> = self.refs.local.iter().map(|b| refname(&b.name)).collect();
        self.then(
            ctx,
            move || {
                let folder = store::folder(&repo)?;
                let index = store::list(&folder);
                if index.keys().all(|name| known.contains(name)) {
                    return Ok((index, Vec::new()));
                }
                let mut moved = follow::follow(&repo, &folder, "", 0).moved;
                moved.retain(|(from, _)| !known.contains(from));
                Ok((store::list(&folder), moved))
            },
            move |tab, found: Result<_, String>, _| {
                let state = &mut tab.task_context;
                let same = (state.index_read.as_ref()).is_some_and(|(_, k)| *k == key);
                if let (true, Ok((index, moved))) = (same, found) {
                    state.index = index;
                    // An open window goes along with its branch's context.
                    if let Some(window) = &mut state.window
                        && let Some((_, to)) =
                            (moved.iter()).find(|(from, _)| *from == refname(&window.branch))
                    {
                        window.branch = short_name(to).to_owned();
                    }
                }
            },
        );
    }
}

/// Refuses to touch the context of `refname` as a leftover when that branch is there again.
fn still_gone(repo: &Path, refname: &str) -> Result<(), String> {
    match check::tip(repo, refname) {
        Some(_) => Err(crate::i18n::text("task-context-leftover-back").to_owned()),
        None => Ok(()),
    }
}
