//! The window's background work: looking at a worktree, listing the hibernated ones, and the
//! steps that change something, one at a time and never while an operation runs in the tab.
//! Each step asks again whether the worktree is in use just before it.

use std::path::{Path, PathBuf};

use super::{Found, Seen, Window};
use crate::git::worktree_cleanup::archive::Store;
use crate::git::worktree_cleanup::{Blocker, build_output, hibernation};
use crate::repo::RepoTab;

/// What a step says, and whether it failed.
type Said = (String, bool);

impl RepoTab {
    pub(super) fn open_storage(&mut self, path: Option<PathBuf>, ctx: &egui::Context) {
        let unavailable = crate::remote::is_remote(&self.path);
        let window = self
            .worktree_storage
            .window
            .get_or_insert_with(Window::default);
        window.unavailable = unavailable;
        window.first = path.clone().or(window.first.take());
        if unavailable {
            return;
        }
        self.read_hibernated(ctx);
        if let Some(path) = path {
            self.look_at_worktree(path, ctx);
        }
    }

    pub(super) fn look_at_worktree(&mut self, path: PathBuf, ctx: &egui::Context) {
        let repo = self.path.clone();
        let current_use = self.worktree_cleanup.resource_presence();
        self.worktree_storage.requests += 1;
        let request = self.worktree_storage.requests;
        let Some(window) = &mut self.worktree_storage.window else {
            return;
        };
        let pending = Seen {
            pending: Some(request),
            ..Seen::default()
        };
        window.seen.insert(path.clone(), pending);
        let folder = path.clone();
        let look = move || {
            let in_use = current_use(&repo, &folder)?;
            Ok(Found {
                build: build_output::inspect(&repo, &folder, in_use.as_deref())?,
                hibernation: hibernation::look(&repo, &folder, in_use)?,
            })
        };
        self.then_or(ctx, false, Err, look, move |tab, found, _| {
            let window = tab.worktree_storage.window.as_mut();
            if let Some(seen) = window.and_then(|w| w.seen.get_mut(&path))
                && seen.pending == Some(request)
            {
                seen.pending = None;
                seen.found = Some(found);
            }
        });
    }

    fn read_hibernated(&mut self, ctx: &egui::Context) {
        self.worktree_storage.requests += 1;
        let request = self.worktree_storage.requests;
        let Some(window) = &mut self.worktree_storage.window else {
            return;
        };
        window.listing = Some(request);
        let repo = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
            move || hibernation::list(&repo),
            move |tab, listed, _| {
                if let Some(window) = &mut tab.worktree_storage.window
                    && window.listing == Some(request)
                {
                    window.listing = None;
                    window.hibernated = Some(listed);
                }
            },
        );
    }

    pub(super) fn delete_build_output(&mut self, path: PathBuf, ctx: &egui::Context) {
        let Some(plan) = self.storage_found(&path).map(|f| f.build.clone()) else {
            return;
        };
        let repo = self.path.clone();
        let current_use = self.worktree_cleanup.resource_presence();
        let folder = path.clone();
        self.storage_step(Some(path), ctx, move || {
            let in_use = current_use(&repo, &folder)?;
            build_output::delete(&repo, &folder, in_use.as_deref(), &plan).map(said_deleted)
        });
    }

    pub(super) fn hibernate_worktree(&mut self, path: PathBuf, ctx: &egui::Context) {
        let Some(look) = self.storage_found(&path).map(|f| f.hibernation.clone()) else {
            return;
        };
        let repo = self.path.clone();
        let current_use = self.worktree_cleanup.resource_presence();
        let folder = path.clone();
        self.storage_step(Some(path), ctx, move || {
            let in_use = current_use(&repo, &folder)?;
            hibernation::hibernate(&repo, &look, in_use, crate::git::now())
                .map(|outcome| said_hibernated(&folder, outcome))
        });
    }

    pub(super) fn restore_hibernated(&mut self, id: String, ctx: &egui::Context) {
        let repo = self.path.clone();
        self.storage_step(None, ctx, move || {
            hibernation::restore(&repo, &id).map(|back| (super::view::came_back(&back), false))
        });
    }

    pub(super) fn purge_hibernated(&mut self, id: String, ctx: &egui::Context) {
        let window = self.worktree_storage.window.as_ref();
        let retained = window
            .and_then(|w| w.hibernated.as_ref()?.as_ref().ok())
            .and_then(|all| all.iter().find(|h| h.record.id == id))
            .and_then(|h| h.retained.clone());
        let Some(directory) = retained else {
            return;
        };
        let repo = self.path.clone();
        let current_use = self.worktree_cleanup.resource_presence();
        self.storage_step(None, ctx, move || {
            Store::purge_recovery(&repo, &directory, |path| current_use(&repo, path))?;
            Ok((
                crate::i18n::text("worktree-storage-purged").to_owned(),
                false,
            ))
        });
    }

    pub(super) fn forget_hibernated(&mut self, id: String, ctx: &egui::Context) {
        let repo = self.path.clone();
        self.storage_step(None, ctx, move || {
            hibernation::forget(&repo, &id)?;
            Ok((
                crate::i18n::text("worktree-storage-forgotten").to_owned(),
                false,
            ))
        });
    }

    fn storage_found(&self, path: &Path) -> Option<&Found> {
        let window = self.worktree_storage.window.as_ref()?;
        window.seen.get(path)?.found.as_ref()?.as_ref().ok()
    }

    /// Runs `step` in the background, then says how it went and reads what it changed again;
    /// `path` is the worktree it is about, looked at again if it is still there.
    fn storage_step(
        &mut self,
        path: Option<PathBuf>,
        ctx: &egui::Context,
        step: impl FnOnce() -> Result<Said, String> + Send + 'static,
    ) {
        let busy = self.busy_op.is_some();
        let Some(window) = &mut self.worktree_storage.window else {
            return;
        };
        if window.running || busy {
            return;
        }
        window.running = true;
        window.said = None;
        self.then_or(ctx, true, Err, step, move |tab, result, ctx| {
            let Some(window) = &mut tab.worktree_storage.window else {
                return;
            };
            window.running = false;
            window.armed = None;
            window.said = Some(result.unwrap_or_else(|e| (e, true)));
            if let Some(path) = path {
                window.seen.remove(&path);
                if path.is_dir() {
                    tab.look_at_worktree(path, ctx);
                }
            }
            tab.reload(ctx);
            tab.read_hibernated(ctx);
        });
    }
}

/// What keeps it, in one line.
pub(super) fn why(blockers: &[Blocker]) -> String {
    let all: Vec<String> = blockers.iter().map(Blocker::describe).collect();
    all.join("; ")
}

fn kept(blockers: &[Blocker]) -> Said {
    let text = crate::i18n::message("worktree-cleanup-kept", &[("why", why(blockers).into())]);
    (text, true)
}

fn changed() -> Said {
    let text = crate::i18n::text("worktree-storage-changed").to_owned();
    (text, true)
}

fn said_deleted(outcome: build_output::Outcome) -> Said {
    match outcome {
        build_output::Outcome::Kept(blockers) => kept(&blockers),
        build_output::Outcome::Changed => changed(),
        build_output::Outcome::Deleted { freed, failed } => {
            let freed = freed.describe();
            match failed.first() {
                None => (
                    crate::i18n::message("worktree-storage-deleted", &[("freed", freed.into())]),
                    false,
                ),
                Some((path, error)) => (
                    crate::i18n::message(
                        "worktree-storage-deleted-partly",
                        &[
                            ("freed", freed.into()),
                            ("count", failed.len().into()),
                            ("path", path.display().to_string().into()),
                            ("error", error.clone().into()),
                        ],
                    ),
                    true,
                ),
            }
        }
    }
}

fn said_hibernated(path: &Path, outcome: hibernation::Outcome) -> Said {
    match outcome {
        hibernation::Outcome::Kept(blockers) => kept(&blockers),
        hibernation::Outcome::Changed => changed(),
        hibernation::Outcome::Hibernated => (
            crate::i18n::message(
                "worktree-storage-hibernated",
                &[("path", path.display().to_string().into())],
            ),
            false,
        ),
    }
}
