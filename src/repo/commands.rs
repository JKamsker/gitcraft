//! The tab's everyday git commands: checkout, push, commit, creating a pull request.

use std::time::Instant;

use super::actions::BranchRef;
use super::messages::spawn_or;
use super::{Action, Msg, OpKind, Refresh, RepoTab, Undo, sidebar};
use crate::forge::{self, NewPullRequest};
use crate::git::{self, Branch, InProgress};

mod plans;
use plans::{
    CommitBox, checkout_fast_forward_steps, checkout_remote_steps, checkout_steps, checkout_undo,
    continue_steps, track_steps,
};
pub(in crate::repo) use plans::{checkout_pull_steps, checkout_pull_undo, checkout_remote_undo};

impl RepoTab {
    /// The checked-out branch, or HEAD's commit when detached (empty without commits).
    fn checked_out(&self) -> String {
        self.refs
            .current
            .clone()
            .unwrap_or_else(|| self.refs.head.clone())
    }

    pub(super) fn checkout(&mut self, target: &str, ctx: &egui::Context) {
        if refuse_option_like(target, &mut self.status) {
            return;
        }
        self.run_undoable(
            &format!("Checkout {target}"),
            checkout_steps(target),
            Refresh::All,
            checkout_undo(&self.checked_out(), target),
            ctx,
        );
    }

    /// Checkout and `pull --ff-only`; undoing goes back and puts the branch where it was.
    pub(super) fn checkout_pull(&mut self, branch: &str, ctx: &egui::Context) {
        let previous = self.checked_out();
        let Some(was) = self
            .refs
            .local
            .iter()
            .find(|b| b.name == branch)
            .map(|b| b.target.clone())
        else {
            return self.checkout(branch, ctx);
        };
        if refuse_option_like(branch, &mut self.status) {
            return;
        }
        let run = checkout_pull_steps(branch, &was);
        let undo = checkout_pull_undo(&previous, branch, &was, &run);
        self.run_undoable(
            &format!("Checkout and pull {branch}"),
            run,
            Refresh::All,
            undo,
            ctx,
        );
    }

    pub(super) fn checkout_remote(&mut self, remote_branch: &str, ctx: &egui::Context) {
        // `origin/feature` → local `feature` tracking it (or just switch if it exists); `feat`
        // for `my/fork/feat` of the remote `my/fork`, `main` for `remotes/origin/main`.
        let remotes: Vec<&str> = self.remotes.iter().map(|r| r.name.as_str()).collect();
        let local = local_name_of(remote_branch, &remotes);
        // The name comes from the remote (a pull request's branch…).
        if refuse_option_like(remote_branch, &mut self.status)
            || refuse_option_like(&local, &mut self.status)
        {
            return;
        }
        if let Some(b) = self.refs.local.iter().find(|b| b.name == local) {
            // The remote's state is what was asked for: a local branch tracking it and only
            // behind it is brought up to it, not checked out stale. One with commits of its
            // own (or tracking another branch) is only switched to, losing nothing.
            let start = remote_start(remote_branch);
            if trails_remote(b, &start) {
                let (was, previous) = (b.target.clone(), self.checked_out());
                let run = checkout_fast_forward_steps(&local, &was, &start);
                let undo = checkout_pull_undo(&previous, &local, &was, &run);
                self.run_undoable(
                    &format!("Checkout and pull {local}"),
                    run,
                    Refresh::All,
                    undo,
                    ctx,
                );
            } else {
                self.checkout(&local, ctx);
            }
            return;
        }
        let undo = checkout_remote_undo(&self.checked_out(), &local, remote_branch);
        self.run_undoable(
            &format!("Checkout {local}"),
            checkout_remote_steps(&local, remote_branch),
            Refresh::All,
            undo,
            ctx,
        );
    }

    pub(super) fn default_remote(&self) -> Option<String> {
        self.remotes
            .iter()
            .map(|r| r.name.as_str())
            .find(|r| *r == "origin")
            .or_else(|| self.remotes.first().map(|r| r.name.as_str()))
            .map(str::to_owned)
    }

    /// The remote and the branch on it that the remote-tracking `upstream` (`origin/main`) is.
    pub(super) fn split_upstream<'a>(&self, upstream: &'a str) -> Option<(String, &'a str)> {
        let names: Vec<&str> = self.remotes.iter().map(|r| r.name.as_str()).collect();
        let remote = sidebar::remote_of(upstream, &names)?;
        Some((remote.to_owned(), sidebar::remote_short(upstream, remote)?))
    }

    /// Pushes `b`, checked out or not: to the branch it tracks, else publishes it on the
    /// default remote and tracks that. With where it goes: `origin/main`, or `origin`.
    pub(super) fn push_branch(&self, b: &Branch) -> Option<(String, Action)> {
        if self.gerrit.is_some() {
            let mut dialog = self.review_dialog_for(Some(&b.name))?;
            if let super::Dialog::GerritReview { head, .. } = &mut dialog {
                *head = b.target.clone();
            }
            return Some((
                crate::i18n::text("repo-core-0345").to_owned(),
                Action::Dialog(dialog),
            ));
        }
        Some((
            crate::i18n::text("repo-core-0346").into(),
            Action::RepositoryTools(super::repository_tools::Act::PushBranch(
                b.name.clone(),
                b.target.clone(),
            )),
        ))
    }

    /// Makes `branch` track `upstream` (`origin/main`) through its config, which works even
    /// when the remote branch is gone (`git branch -u` refuses then).
    pub(super) fn track_ops(&self, branch: &str, upstream: &str) -> Vec<Vec<String>> {
        let Some((remote, name)) = self.split_upstream(upstream) else {
            return Vec::new();
        };
        track_steps(branch, &remote, name)
    }

    /// The web page of the repository: the one of the remote the checked-out branch tracks
    /// (a fork's, not the repository it was forked from), else of the default remote.
    pub(super) fn web_page(&self) -> Option<String> {
        let tracked = self
            .refs
            .current
            .as_ref()
            .and_then(|c| self.refs.local.iter().find(|b| &b.name == c))
            .and_then(|b| self.split_upstream(&b.upstream))
            .map(|(remote, _)| remote);
        let remote = tracked.or_else(|| self.default_remote())?;
        let url = &self.remotes.iter().find(|r| r.name == remote)?.url;
        forge::web_url(url)
    }

    pub(super) fn commit(&mut self, ctx: &egui::Context) {
        if !self.work.conflicted.is_empty() {
            self.status = Some(crate::repo::Notice::plain((
                crate::i18n::text("repo-core-0351").to_owned(),
                true,
            )));
            return;
        }
        // A restack's rebase goes on as the restack: the layers after it too.
        if self.stacks.restack_here().is_some()
            && self.work.in_progress == Some(git::InProgress::Rebase)
        {
            self.resume_restack(ctx);
            return;
        }
        // A rebase or patch stopped on conflicts finishes with `--continue`, not a new commit.
        if let Some(state) = self.work.in_progress.filter(|s| s.continues()) {
            let label = format!("Continue {}", state.label().to_lowercase());
            // Stopped at a commit to edit, with the changes not staged: they go into it, as a
            // commit stages everything when nothing is (git would refuse, talking of conflicts).
            let stage_all = state == InProgress::Rebase
                && self.work.staged.is_empty()
                && !self.work.unstaged.is_empty();
            let steps = continue_steps(state.command(), stage_all);
            // A fold stopped on a conflict is undone as the whole fold.
            if let Some((label, kind)) = self.fold_continue(state) {
                self.run_ops(&label, steps, Refresh::All, kind, ctx);
                return;
            }
            self.run_ops(&label, steps, Refresh::All, OpKind::plain(), ctx);
            return;
        }
        let summary = self.commit_summary.trim();
        if summary.is_empty() {
            self.status = Some(crate::repo::Notice::plain((
                crate::i18n::text("repo-core-0355").to_owned(),
                true,
            )));
            return;
        }
        let checked_out = self.checked_out_ref();
        let steps = CommitBox {
            summary,
            body: self.commit_body.trim(),
            amend: self.amend,
            sign_off: self.signs_off(),
            // Nothing staged: commit everything, like "Stage all and commit" (an amend with
            // nothing staged only rewrites the message).
            stage_all: self.work.staged.is_empty() && !self.amend,
            gerrit: (self.gerrit.is_some()).then_some((&checked_out, &self.refs.head)),
        }
        .steps();
        // Ticked to skip its hooks: this commit only.
        let steps = self.skip_hooks.commit_steps(steps);
        let label = if self.amend { "Amend" } else { "Commit" };
        self.run_undoable(
            label,
            steps,
            Refresh::All,
            Undo::HeadMove { mode: "--soft" },
            ctx,
        );
    }

    /// Publishes `branch` on the forge's remote, then opens a pull (or merge) request for it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_pr(
        &mut self,
        branch: String,
        base: String,
        title: String,
        body: String,
        draft: bool,
        reviewers: Vec<String>,
        ctx: &egui::Context,
    ) {
        let Some(hosting) = self.hosting.clone() else {
            return;
        };
        if self.busy_op.is_some() {
            return;
        }
        // Explicitly publishing a PR uses its hosting remote; ordinary Push/Fetch still
        // use their existing Git transport routing. Selecting the forge runs no Git writes.
        let Some(remote) = self.primary_forge_remote().map(str::to_owned) else {
            return;
        };
        let label = format!("Create {}", hosting.forge.noun());
        self.busy_op = Some(label.clone());
        self.op_started = Some(Instant::now());
        // Signing in after this fails must not run some earlier operation again.
        self.last_op = None;
        let path = self.path.clone();
        let creds = self.credentials.clone();
        // Ended all the same if it panics: the tab stays busy until then.
        let failed = {
            let label = label.clone();
            move |e| Msg::OpDone {
                label,
                result: Err(e),
                refresh: Refresh::All,
                kind: OpKind::plain(),
                quiet: false,
                stopped: 0,
            }
        };
        spawn_or(&self.forge_operation_sender(), ctx, failed, move || {
            // Publish the branch first, so the forge can see it.
            // No `:dst`, which would bypass `remote.<name>.push`.
            let refspec = format!("refs/heads/{branch}");
            let pushed = git::run_with(
                Some(&path),
                // push.default=upstream would push it to the branch it tracks.
                &["-c", "push.default=simple", "push", "-u", &remote, &refspec],
                creds.as_ref(),
            );
            let result = pushed.and_then(|_| {
                let new = NewPullRequest {
                    branch: &branch,
                    base: &base,
                    title: &title,
                    body: &body,
                    draft,
                    reviewers: &reviewers,
                };
                hosting.forge.provider().create(&path, &hosting, &new)
            });
            Msg::OpDone {
                label,
                result,
                refresh: Refresh::All,
                kind: OpKind::plain(),
                quiet: false,
                stopped: 0,
            }
        });
    }
}

/// The local branch to check the remote-tracking branch `name` out as: its name on the remote
/// (`remotes`: the configured ones), or what follows the first `/` for a remote not configured.
pub(super) fn local_name_of(name: &str, remotes: &[&str]) -> String {
    sidebar::remote_of(name, remotes)
        .and_then(|r| sidebar::remote_short(name, r))
        .or_else(|| name.split_once('/').map(|(_, b)| b))
        .unwrap_or(name)
        .to_owned()
}

/// The full ref of the remote-tracking branch `name` (`origin/x`) to start a branch from: a
/// tag named `origin/x` would be what the short name means to git (or make it ambiguous).
pub(super) fn remote_start(name: &str) -> String {
    if name.starts_with("refs/") {
        name.to_owned()
    } else if name.starts_with("remotes/") {
        format!("refs/{name}")
    } else {
        BranchRef::remote(name).full()
    }
}

/// Whether the local branch `b` tracks the remote-tracking branch `remote` (a full ref) and is
/// behind it with no commits of its own, so that it can be fast-forwarded to it.
fn trails_remote(b: &Branch, remote: &str) -> bool {
    // `%(upstream:short)` is `remotes/origin/x` when a tag or branch is called `origin/x` too.
    let upstream = b.upstream.strip_prefix("remotes/").unwrap_or(&b.upstream);
    remote.strip_prefix("refs/remotes/") == Some(upstream)
        && matches!(b.ahead_behind(), (0, behind) if behind > 0)
}

/// Refuses (saying so in `status`) a branch or commit name git would read as an option: one
/// from a remote or a pull request can be anything a ref name may be.
pub(super) fn refuse_option_like(name: &str, status: &mut Option<super::Notice>) -> bool {
    let bad = name.is_empty() || name.starts_with('-');
    if bad {
        *status = Some(super::Notice::plain((
            crate::i18n::message("repo-core-0369", &[("name", name.to_string().into())]),
            true,
        )));
    }
    bad
}

#[cfg(test)]
#[path = "direct_tests/commands_tests.rs"]
mod tests;
