//! Push and Sync, and what happens when a push is refused: the remote is checked in the
//! background, and a banner says how the branch and the remote branch stand, with
//! _Pull, then push_ and _Force push (with lease)…_ when that can help. A refusal by the remote
//! itself (a hook, a protected branch) shows git's message in full and offers no force push.

mod commands;
mod completion;
pub(super) mod palette;
pub(super) use commands::*;

mod banner;
mod check;
mod porcelain;
#[cfg(test)]
mod tests;

use super::messages::{Msg, spawn_or};
use super::operations::OperationPlan;
use super::pull::PullMode;
use super::{Dialog, OpKind, Refresh, RepoTab, Undo};
use crate::git;
use crate::settings::Settings;

use check::{Checked, Rejection, Target};
use porcelain::Refusal;

/// The labels of Sync's steps (the pull's is also its undo's).
const SYNC_PULL: &str = "Sync: pull";
const SYNC_PUSH: &str = "Sync: push";
const SYNC_PUBLISH: &str = "Sync: publish";

/// What the banner's buttons ask for.
#[derive(Clone, Debug)]
pub(crate) enum PushAct {
    /// Pull from the remote branch the push was refused by, the way the settings say: the
    /// branch is only behind, there is nothing to push.
    Pull,
    /// Pull from the remote branch the push was refused by (the way `mode` says, else the
    /// settings'), then push again.
    PullThenPush(Option<PullMode>),
    /// Ask before replacing the remote branch with the branch (with a lease).
    ConfirmForce,
    /// Publish the branch on this remote, and track it.
    Publish(String),
    /// Push again to the same place (the remote has nothing the branch doesn't any more, or
    /// its branch is gone).
    PushAgain,
    /// Look at the remote again.
    CheckAgain,
    Dismiss,
}

/// What the banner under the toolbar shows.
#[derive(Clone, Debug)]
pub(crate) enum Banner {
    /// The remote has commits the branch doesn't.
    Rejected(Box<Rejection>),
    /// The remote said no itself: its whole message.
    Refused { branch: String, message: String },
    /// The branch tracks nothing, and there is more than one remote to publish it on.
    NoUpstream {
        branch: String,
        remotes: Vec<String>,
    },
    /// The remote branch the push went to is gone.
    Gone {
        branch: String,
        target: Target,
        publish: bool,
    },
    /// HEAD is on no branch.
    Detached,
}

impl Banner {
    /// The branch it is about, if any: it goes once another one is checked out.
    fn branch(&self) -> Option<&str> {
        match self {
            Banner::Rejected(r) => Some(&r.branch),
            Banner::Refused { branch, .. }
            | Banner::NoUpstream { branch, .. }
            | Banner::Gone { branch, .. } => Some(branch),
            Banner::Detached => None,
        }
    }
}

/// A push started, kept to make sense of its failure.
#[derive(Clone, Debug)]
struct Attempt {
    label: String,
    branch: String,
    /// Where it goes, when it says so itself (a publish, a force push, a push after a pull
    /// from the banner); a plain `git push` goes where git's config says.
    target: Option<Target>,
    /// The commit pushed, for a push of one (a force push).
    commit: Option<String>,
    publish: bool,
    /// What the status line says once it went through, if more than "done".
    done: Option<String>,
}

/// A push waiting for an operation to end: Sync's push, after its pull.
#[derive(Clone, Debug)]
struct Chain {
    /// The label of the operation it waits for.
    after: String,
    /// What is pushed then: to the place the banner's pull came from, or (`target: None`)
    /// where git's config says.
    push: Attempt,
    /// The pull is done, and what is waited for now is what ran after it (updating the
    /// submodules): the push follows whatever came of that.
    pulled: bool,
}

/// The tab's push state.
#[derive(Default)]
pub(crate) struct PushFlow {
    attempt: Option<Attempt>,
    pub(crate) banner: Option<Banner>,
    then_push: Option<Chain>,
}

impl PushFlow {
    /// Only the ordinary Push/Sync flow skips the optional history checklist.
    /// Force attempts have a pinned commit and retain their explicit review.
    pub(in crate::repo) fn ordinary_attempt(&self, label: &str) -> bool {
        self.attempt
            .as_ref()
            .is_some_and(|a| a.label == label && a.commit.is_none())
    }
}

impl RepoTab {
    /// The toolbar's Push: the checked-out branch, to where it goes.
    pub(super) fn push(&mut self, ctx: &egui::Context) {
        if self.echo_push_pending() {
            return;
        }
        if let Some(dialog) = self.review_dialog() {
            // One that waited for another operation comes late.
            if self.may_open_late("Push") {
                self.show_dialog(dialog);
            } else {
                // What waits behind it was asked for on top of this push.
                self.after_op(false, false, ctx);
            }
            return;
        }
        self.push_labelled("Push", None, ctx);
    }

    /// The checked-out branch, as `label`; `done`: the status line once it went through.
    fn push_labelled(&mut self, label: &str, done: Option<String>, ctx: &egui::Context) {
        if self.busy_op.is_some() {
            return;
        }
        let Some(current) = self.refs.current.clone() else {
            self.push_flow.banner = Some(Banner::Detached);
            return;
        };
        if let Some(args) = super::forks::plan::renamed_push(self.forks.setup(), &current) {
            let attempt = Attempt {
                label: label.to_owned(),
                branch: current,
                target: None,
                commit: None,
                publish: false,
                done,
            };
            self.start_push(attempt, renamed_push_ops(args), ctx);
            return;
        }
        if self.tracks(&current) {
            let attempt = Attempt {
                label: label.to_owned(),
                branch: current,
                target: None,
                commit: None,
                publish: false,
                done,
            };
            self.start_push(attempt, tracked_push_ops(), ctx);
            return;
        }
        // A first push: publish it and track the remote one, on the one remote there is, or the
        // one picked.
        let remotes = self.remote_names();
        match remotes.len() {
            0 => self.say(crate::repo::Notice::plain((
                "This repository has no remote to push to".to_owned(),
                true,
            ))),
            1 => self.publish(&current, &remotes[0], label, done, ctx),
            _ => {
                self.push_flow.banner = Some(Banner::NoUpstream {
                    branch: current,
                    remotes,
                })
            }
        }
    }

    /// Whether `branch` has an upstream, including one deleted on the remote.
    fn tracks(&self, branch: &str) -> bool {
        self.refs
            .local
            .iter()
            .any(|b| b.name == branch && !b.upstream.is_empty())
    }

    fn tracks_live(&self, branch: &str) -> bool {
        self.refs
            .local
            .iter()
            .any(|b| b.name == branch && !b.upstream.is_empty() && !b.upstream_gone())
    }

    /// Publishes `branch` on `remote` and tracks it (under its own name, unless the remote's
    /// push refspecs say otherwise).
    fn publish(
        &mut self,
        branch: &str,
        remote: &str,
        label: &str,
        done: Option<String>,
        ctx: &egui::Context,
    ) {
        let target = Target {
            remote: remote.to_owned(),
            branch: branch.to_owned(),
        };
        let attempt = Attempt {
            label: label.to_owned(),
            branch: branch.to_owned(),
            target: Some(target),
            commit: None,
            publish: true,
            done,
        };
        self.start_push(attempt, publish_ops(branch, remote), ctx);
    }

    fn start_push(&mut self, attempt: Attempt, steps: Vec<Vec<String>>, ctx: &egui::Context) {
        if self.echo_push_pending() {
            return;
        }
        if self.busy_op.is_some() {
            return;
        }
        let label = attempt.label.clone();
        self.push_flow.banner = None;
        self.push_flow.attempt = Some(attempt);
        let steps = self.skip_hooks.push_steps(steps);
        // Resolve the exact ordinary target before optional reviewer echo captures it.
        // Preparation runs in the background, without a consent dialog or history scan.
        self.hold_busy(label.clone());
        let control = self.follow_op(&steps, false, ctx);
        let path = self.path.clone();
        spawn_or(
            &self.tx,
            ctx,
            {
                let label = label.clone();
                move |error| {
                    Msg::Then(Box::new(move |tab, ctx| {
                        tab.let_go_busy();
                        tab.op_done(label, Err(error), Refresh::All, OpKind::plain(), false, ctx);
                    }))
                }
            },
            move || {
                let began = std::time::Instant::now();
                let prepared = crate::push_preflight::prepare_ordinary_push(&path, &steps, &|| {
                    !control.is_cancelled() && began.elapsed() < std::time::Duration::from_secs(120)
                });
                Msg::Then(Box::new(move |tab, ctx| {
                    tab.let_go_busy();
                    match prepared {
                        Ok(steps) if !control.is_cancelled() => {
                            tab.running = None;
                            tab.run_ops(&label, steps, Refresh::All, OpKind::plain(), ctx);
                            if tab.busy_op.is_none() && !tab.echo_push_pending() {
                                tab.after_op(false, false, ctx);
                            }
                        }
                        result => tab.op_done(
                            label,
                            Err(result.err().unwrap_or_else(|| git::CANCELLED.into())),
                            Refresh::All,
                            OpKind::plain(),
                            false,
                            ctx,
                        ),
                    }
                }))
            },
        );
    }

    /// Sync: pulls the checked-out branch the way the settings say, then pushes it. It stops
    /// at the pull when that fails (on conflicts, which are left to resolve).
    pub(super) fn sync(&mut self, ctx: &egui::Context) {
        if self.echo_push_pending() {
            return;
        }
        if let Some(dialog) = self.review_dialog() {
            self.show_dialog(dialog);
            return;
        }
        if self.busy_op.is_some() {
            return;
        }
        let Some(current) = self.refs.current.clone() else {
            self.push_flow.banner = Some(Banner::Detached);
            return;
        };
        if !self.tracks_live(&current) {
            // Nothing to pull from: publishing is all there is to do.
            let done = format!("Sync: {current} published (it had nothing to pull)");
            self.push_labelled(SYNC_PUBLISH, Some(done), ctx);
            return;
        }
        let mode = Settings::get(ctx).pull_mode;
        let push = Attempt {
            label: SYNC_PUSH.to_owned(),
            branch: current.clone(),
            target: None,
            commit: None,
            publish: false,
            done: Some(format!("Sync: {current} pulled and pushed")),
        };
        self.pull_then(SYNC_PULL, mode.steps(), push, ctx);
    }

    /// Pulls (undoably) as `label`, then runs `push`.
    fn pull_then(
        &mut self,
        label: &str,
        steps: Vec<Vec<String>>,
        push: Attempt,
        ctx: &egui::Context,
    ) {
        self.push_flow.banner = None;
        self.push_flow.then_push = Some(Chain {
            after: label.to_owned(),
            push,
            pulled: false,
        });
        self.pull_steps(label, steps, ctx);
    }

    fn pull_steps(&mut self, label: &str, steps: Vec<Vec<String>>, ctx: &egui::Context) {
        self.run_undoable(
            label,
            steps,
            Refresh::All,
            Undo::HeadMove { mode: "--keep" },
            ctx,
        );
    }

    /// What the banner asked for.
    pub(super) fn push_act(&mut self, act: PushAct, ctx: &egui::Context) {
        if self.echo_push_pending() {
            return;
        }
        if self.busy_op.is_some() && !matches!(act, PushAct::Dismiss) {
            return;
        }
        match act {
            PushAct::Dismiss => self.push_flow.banner = None,
            PushAct::Publish(remote) => {
                if let Some(Banner::NoUpstream { branch, .. }) = self.push_flow.banner.take() {
                    let label = format!("Push {branch} to {remote}");
                    self.publish(&branch, &remote, &label, None, ctx);
                }
            }
            PushAct::PushAgain => match self.push_flow.banner.take() {
                Some(Banner::Gone {
                    branch,
                    target,
                    publish,
                }) => self.push_to(&branch, &target, publish, ctx),
                Some(Banner::Rejected(r)) => self.push_to(&r.branch, &r.target, r.publish, ctx),
                other => self.push_flow.banner = other,
            },
            PushAct::Pull => {
                if let Some(Banner::Rejected(r)) = self.push_flow.banner.take() {
                    let mode = Settings::get(ctx).pull_mode;
                    let label = format!("Pull {}", r.target.label());
                    self.pull_steps(&label, pull_from(mode, &r.target), ctx);
                }
            }
            PushAct::PullThenPush(mode) => {
                if let Some(Banner::Rejected(r)) = self.push_flow.banner.clone() {
                    let mode = mode.unwrap_or(Settings::get(ctx).pull_mode);
                    let (mut push, _) = explicit_push(&r.branch, &r.target, r.publish, "Push");
                    push.done = Some(format!(
                        "{} pulled from {} and pushed",
                        r.branch,
                        r.target.label()
                    ));
                    let label = format!("Pull {}", r.target.label());
                    self.pull_then(&label, pull_from(mode, &r.target), push, ctx);
                }
            }
            PushAct::ConfirmForce => {
                if let Some(Banner::Rejected(r)) = &self.push_flow.banner {
                    let (attempt, dialog) = force_dialog(r);
                    self.push_flow.attempt = Some(attempt);
                    self.show_dialog(dialog);
                }
            }
            PushAct::CheckAgain => {
                if let Some(Banner::Rejected(r)) = self.push_flow.banner.clone() {
                    let q = check::Question {
                        branch: r.branch.clone(),
                        target: Some(r.target.clone()),
                        to: format!("refs/heads/{}", r.target.branch),
                        remotes: self.remote_names(),
                        publish: r.publish,
                        moved: false,
                    };
                    self.check_remote(q, ctx);
                }
            }
        }
    }

    /// Pushes `branch` to `target` explicitly.
    fn push_to(&mut self, branch: &str, target: &Target, publish: bool, ctx: &egui::Context) {
        let (attempt, steps) = explicit_push(branch, target, publish, "Push");
        self.start_push(attempt, steps, ctx);
    }

    /// Runs the push a chain waited for.
    fn chained_push(&mut self, attempt: Attempt, ctx: &egui::Context) {
        match attempt.target.clone() {
            Some(t) => {
                let (mut explicit, steps) =
                    explicit_push(&attempt.branch, &t, attempt.publish, &attempt.label);
                explicit.done = attempt.done;
                self.start_push(explicit, steps, ctx);
            }
            None => self.push_labelled(&attempt.label, attempt.done, ctx),
        }
    }

    fn remote_names(&self) -> Vec<String> {
        self.remotes.iter().map(|r| r.name.clone()).collect()
    }
}
