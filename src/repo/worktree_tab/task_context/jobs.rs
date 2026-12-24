//! The task context's background reads: a branch's context, checked against the repository, and
//! the next steps the worktree switcher shows. Both first let the contexts follow the branches
//! renamed meanwhile. Answers to an earlier request than the window's latest are dropped.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use super::held::hold;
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
            since: now(),
            draft: Draft::default(),
            base: Ok(None),
            read: None,
            pending: None,
            said: None,
            new_pin: String::new(),
            unavailable,
        });
        if !unavailable {
            self.read_task_context(ctx);
        }
    }

    /// Reads the window's context again and checks it against the repository; what is typed
    /// stays.
    pub(super) fn read_task_context(&mut self, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if window.unavailable {
            return;
        }
        let (branch, since) = (window.branch.clone(), window.since);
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
                let asked = refname(&branch);
                let followed = hold(&folder)
                    .and_then(|held| follow::follow(&repo, &folder, &asked, since, &held));
                let name = followed.as_ref().map_or(&asked, |f| &f.name);
                let saved = store::load(&folder, name);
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
                if let Ok(read) = &read {
                    if let Ok(followed) = &read.followed {
                        window.branch = short_name(&followed.name).to_owned();
                        window.since = followed.since;
                        if !followed.moved.is_empty() {
                            tab.task_context.index_read = None;
                        }
                    }
                    window.take_in(&read.saved);
                }
                window.read = Some(read);
            },
        );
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
                    return Ok(index);
                }
                // The names can be read without this; the window says why it failed.
                let _ = hold(&folder).and_then(|held| follow::follow(&repo, &folder, "", 0, &held));
                Ok(store::list(&folder))
            },
            move |tab, index: Result<_, String>, _| {
                let same = (tab.task_context.index_read.as_ref()).is_some_and(|(_, k)| *k == key);
                if let (true, Ok(index)) = (same, index) {
                    tab.task_context.index = index;
                }
            },
        );
    }
}
