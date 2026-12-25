//! The task context's background reads: a branch's context, checked against the repository, and
//! the next steps the worktree switcher shows. The first lets the contexts follow the branches
//! renamed meanwhile; so does the other when it finds one whose branch it doesn't know.
//! Answers to an earlier request than the window's latest are dropped.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use super::held::hold;
use super::{Draft, INDEX_FOR, Read, Window, check, follow, now, refname, store};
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
        self.leave_task_context();
        if let Some(left) = self.left_task_context(&branch) {
            let reading = left.pending.is_some();
            self.task_context.window = Some(left);
            if !reading {
                self.read_task_context(ctx);
            }
            return;
        }
        let unavailable = crate::remote::is_remote(&self.path);
        self.task_context.window = Some(Window {
            branch,
            since: now(),
            checked_out: None,
            was: None,
            draft: Draft::default(),
            base: Ok(None),
            read: None,
            pending: None,
            saving: false,
            said: None,
            new_pin: String::new(),
            new_range: String::new(),
            unavailable,
        });
        if !unavailable {
            self.read_task_context(ctx);
        }
    }

    /// Reads the window's context again and checks it against the repository; what is typed
    /// stays.
    pub(super) fn read_task_context(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.task_context.window else {
            return;
        };
        if window.unavailable {
            return;
        }
        self.task_context.requests += 1;
        let request = self.task_context.requests;
        (window.pending, window.saving) = (Some(request), false);
        window.checked_out.clone_from(&self.refs.current);
        let (branch, since) = (window.branch.clone(), window.since);
        let worktree = self.task_worktree(&branch);
        let repo = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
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
                let Some(window) = tab.asking_task_context(request) else {
                    return;
                };
                window.pending = None;
                let mut moved = false;
                if let Ok(read) = &read {
                    if let Ok(followed) = &read.followed {
                        window.known_as(followed);
                        moved = !followed.moved.is_empty();
                    }
                    window.take_in(&read.saved);
                }
                window.read = Some(read);
                if moved {
                    tab.task_context.index_read = None;
                }
            },
        );
    }

    /// Reads the window's context again once another branch is checked out than at the last
    /// read: that may be this one, renamed, and its commands run where it is checked out.
    pub(super) fn recheck_task_branch(&mut self, ctx: &egui::Context) {
        let window = self.task_context.window.as_ref();
        if window.is_some_and(|w| w.pending.is_none() && w.checked_out != self.refs.current) {
            self.read_task_context(ctx);
        }
    }

    /// Reads the next steps the switcher and _Worktree storage_ show when they are due: while
    /// the repository has worktrees to switch between or that window is open, at most once a
    /// minute.
    pub(super) fn refresh_task_index(&mut self, ctx: &egui::Context) {
        let linked = self.worktrees.iter().filter(|w| !w.bare).count() > 1;
        let shown = linked || self.worktree_storage_open();
        if !shown || crate::remote::is_remote(&self.path) {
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
        let settled = self.task_context.index_settled.clone();
        self.then(
            ctx,
            move || {
                let folder = store::folder(&repo)?;
                let index = store::list(&folder);
                if index.keys().all(|name| known.contains(name)) {
                    return Ok((index, None));
                }
                let now = (known, index.keys().cloned().collect());
                if settled.as_ref() == Some(&now) {
                    return Ok((index, settled));
                }
                let followed =
                    hold(&folder).and_then(|held| follow::follow(&repo, &folder, "", 0, &held));
                let index = store::list(&folder);
                // The names can be read without it; it is tried again, and the window says why
                // it failed.
                if followed.is_err() {
                    return Ok((index, None));
                }
                let settled = (now.0, index.keys().cloned().collect());
                Ok((index, Some(settled)))
            },
            move |tab, read: Result<_, String>, _| {
                let state = &mut tab.task_context;
                let same = state.index_read.as_ref().is_some_and(|(_, k)| *k == key);
                if let (true, Ok((index, settled))) = (same, read) {
                    (state.index, state.index_settled) = (index, settled);
                }
            },
        );
    }
}
