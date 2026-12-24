//! Cherry-pick planner (#173 item 14): the earlier commits a commit may need on another branch,
//! each with its evidence and a box to tick. None is ticked by itself. What is ticked is
//! rehearsed in a scratch worktree, with a test command if one is given; only then, and only
//! when asked, is it picked onto the branch checked out.

mod result;
#[cfg(test)]
mod tests;
mod view;

use std::collections::BTreeSet;

use egui::Ui;

use super::common::{self, Slot, SlotState};
use super::{InsightsAct, Kind};
use crate::git::{self, RunStop};
use crate::i18n::{message, text};
use crate::insights::cherry_plan::rehearse::{Outcome, Rehearsal, Rehearse, rehearse};
use crate::insights::cherry_plan::{Limits, PICKED, Plan, plan};
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Dialog, RepoTab, Undo, short};

/// What the view keeps.
#[derive(Default)]
pub(crate) struct State {
    /// The commit to pick, as typed or taken from the graph.
    commit: String,
    /// The branch to pick it onto, as a full ref or `HEAD`.
    target: String,
    /// The test command; none before the repository's own was read.
    command: Option<String>,
    plan: Slot<Plan>,
    /// The earlier commits ticked.
    chosen: BTreeSet<String>,
    rehearsal: Slot<Rehearsal>,
    running: Option<Running>,
}

impl State {
    /// What was asked stays; what was read or played of the repository doesn't.
    pub(super) fn retire_repository(&mut self) {
        *self = Self {
            commit: std::mem::take(&mut self.commit),
            target: std::mem::take(&mut self.target),
            command: self.command.take(),
            chosen: std::mem::take(&mut self.chosen),
            ..Self::default()
        };
    }

    /// The commits to pick, in order: those ticked, then the one asked for.
    fn picks(&self) -> Vec<String> {
        let Some(plan) = self.plan.ready() else {
            return Vec::new();
        };
        plan.earlier
            .iter()
            .map(|e| &e.commit.hash)
            .filter(|hash| self.chosen.contains(*hash))
            .chain([&plan.commit.hash])
            .cloned()
            .collect()
    }

    /// The rehearsal shown, when it is of what is ticked now.
    fn current(&self) -> Option<&Rehearsal> {
        let plan = self.plan.ready()?;
        self.rehearsal
            .ready()
            .filter(|r| r.played.target == plan.target_tip && r.played.picks == self.picks())
    }
}

/// A rehearsal going on. It goes no further than its view: its test command is stopped with it.
struct Running(RunStop);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// What the view asks for.
#[derive(Clone, Debug)]
pub(crate) enum Act {
    /// Open the page on this commit.
    Open(String),
    /// Plan this commit, onto the target chosen.
    Commit(String),
    /// Plan the commit onto this branch.
    Target(String),
    /// Tick an earlier commit, or untick it.
    Toggle(String),
    /// Tick every suggested commit, or none at all.
    ChooseAll(bool),
    Rehearse,
    Stop,
    /// Confirm picking what was rehearsed onto the branch checked out.
    Pick,
}

fn act(a: Act) -> Action {
    Action::Insights(InsightsAct::CherryPlan(a))
}

impl RepoTab {
    fn cherry_plan_state(&mut self) -> Option<&mut State> {
        self.insights.as_mut().map(|v| &mut v.cherry_plan)
    }

    /// Whether a rehearsal is going on: the tab stays awake for it.
    pub(in crate::repo) fn rehearsing_picks(&self) -> bool {
        self.insights
            .as_ref()
            .is_some_and(|v| v.cherry_plan.running.is_some())
    }

    /// The entry of a commit's menu that opens the planner on it.
    pub(in crate::repo) fn cherry_plan_item(
        &self,
        ui: &mut Ui,
        hash: &str,
        merge: bool,
        acts: &mut Vec<Action>,
    ) {
        if crate::menu_item::MenuItem::new(text("cherry-plan-menu"))
            .icon("git-branch-plus")
            .refused(merge.then_some(text("cherry-plan-error-merge")))
            .show(ui)
            .on_hover_text(text("cherry-plan-menu-tip"))
            .clicked()
        {
            acts.push(act(Act::Open(hash.to_owned())));
        }
    }

    /// The commit selected in the graph; the uncommitted changes aren't one.
    fn cherry_plan_selected(&self) -> Option<String> {
        let selected = self.detail_hash.as_ref();
        selected.filter(|h| *h != crate::repo::WIP_HASH).cloned()
    }

    pub(super) fn cherry_plan_load(&mut self, ctx: &egui::Context) {
        let commit = self
            .cherry_plan_selected()
            .unwrap_or_else(|| self.refs.head.clone());
        let target = match &self.refs.current {
            Some(branch) => format!("refs/heads/{branch}"),
            None => "HEAD".to_owned(),
        };
        let repo = self.path.clone();
        let Some(state) = self.cherry_plan_state() else {
            return;
        };
        if state.commit.trim().is_empty() {
            state.commit = commit;
        }
        if state.target.is_empty() {
            state.target = target;
        }
        if state.commit.is_empty() {
            return;
        }
        let same = state.plan.ready().is_some_and(|p| {
            p.target == state.target && p.commit.hash.starts_with(state.commit.trim())
        });
        let request = if same {
            state.plan.start()
        } else {
            state.plan.restart()
        };
        let (commit, target) = (state.commit.trim().to_owned(), state.target.clone());
        let ask_command = state.command.is_none();
        self.insight_then(
            ctx,
            move || {
                let command = ask_command
                    .then(|| git::test_command(&repo, git::DEFAULT_TEST).ok().flatten())
                    .flatten();
                (plan(&repo, &commit, &target, &Limits::default()), command)
            },
            move |tab, (result, command), _| {
                let Some(state) = tab.cherry_plan_state() else {
                    return;
                };
                if !state.plan.accept(request, result) {
                    return;
                }
                if state.command.is_none() {
                    state.command = Some(command.unwrap_or_default());
                }
                if let Some(plan) = state.plan.ready() {
                    let there: BTreeSet<&str> = plan
                        .earlier
                        .iter()
                        .map(|e| e.commit.hash.as_str())
                        .collect();
                    state.chosen.retain(|hash| there.contains(hash.as_str()));
                }
            },
        );
    }

    pub(super) fn cherry_plan_act(&mut self, act: Act, ctx: &egui::Context) {
        if let Act::Open(commit) = act {
            self.open_insights_at(Kind::CherryPlan, ctx, |view| {
                view.cherry_plan.commit = commit
            });
            return;
        }
        let Some(state) = self.cherry_plan_state() else {
            return;
        };
        match act {
            Act::Commit(commit) => {
                state.commit = commit;
                self.cherry_plan_load(ctx);
            }
            Act::Target(target) => {
                state.target = target;
                self.cherry_plan_load(ctx);
            }
            Act::Toggle(hash) => {
                if !state.chosen.remove(&hash) {
                    state.chosen.insert(hash);
                }
            }
            Act::ChooseAll(all) => {
                let suggested = state.plan.ready().filter(|_| all).into_iter();
                state.chosen = suggested
                    .flat_map(|p| p.earlier.iter().filter(|e| e.suggested()))
                    .map(|e| e.commit.hash.clone())
                    .collect();
            }
            Act::Rehearse => self.cherry_plan_rehearse(ctx),
            Act::Stop => {
                if let Some(running) = &state.running {
                    running.0.stop();
                }
            }
            Act::Pick => self.cherry_plan_pick(ctx),
            Act::Open(_) => {}
        }
    }

    fn cherry_plan_rehearse(&mut self, ctx: &egui::Context) {
        let repo = self.path.clone();
        let Some(state) = self.cherry_plan_state().filter(|s| s.running.is_none()) else {
            return;
        };
        let Some(target) = state.plan.ready().map(|p| p.target_tip.clone()) else {
            return;
        };
        let what = Rehearse {
            target,
            picks: state.picks(),
            command: state
                .command
                .clone()
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty()),
        };
        let stop = RunStop::default();
        state.running = Some(Running(stop.clone()));
        let request = state.rehearsal.restart();
        // Files the clone lacks may be fetched: what is checked out must be whole.
        self.insight_run(
            ctx,
            move || rehearse(&repo, &what, &stop),
            move |tab, result, _| {
                if let Some(state) = tab.cherry_plan_state()
                    && state.rehearsal.accept(request, result)
                {
                    state.running = None;
                }
            },
        );
    }

    /// What was rehearsed, as an operation on the branch checked out: none unless that branch is
    /// still where it was rehearsed.
    fn cherry_plan_operation(&self) -> Option<(OperationPlan, Vec<String>)> {
        let state = &self.insights.as_ref()?.cherry_plan;
        let rehearsal = state.current()?;
        let Outcome::Clean { landed, .. } = &rehearsal.outcome else {
            return None;
        };
        let tip = &rehearsal.played.target;
        if landed.is_empty() || self.refs.head != *tip {
            return None;
        }
        let branch = match &self.refs.current {
            Some(branch) => format!("refs/heads/{branch}"),
            None => String::new(),
        };
        let mut args = vec!["cherry-pick".to_owned()];
        args.extend(landed.iter().cloned());
        let plan = OperationPlan::default()
            .expect_symref("HEAD", &branch)
            .expect_ref_at("HEAD", tip)
            .git(&args);
        Some((plan, landed.clone()))
    }

    fn cherry_plan_pick(&mut self, ctx: &egui::Context) {
        if self.is_busy() {
            return;
        }
        let Some((plan, landed)) = self.cherry_plan_operation() else {
            return;
        };
        let onto = self.refs.current.as_deref().unwrap_or("HEAD").to_owned();
        let list: Vec<&str> = landed.iter().map(|hash| short(hash)).collect();
        let args = [("onto", onto.into()), ("commits", list.join(" ").into())];
        // The operation's name in the undo list, as a single cherry-pick's is.
        let title = match list.as_slice() {
            [one] => format!("Cherry-pick {one}"),
            all => format!("Cherry-pick {} commits", all.len()),
        };
        let dialog = Dialog::confirm(
            &title,
            message("cherry-plan-pick-body", &args),
            text("cherry-plan-pick-button"),
            plan.encode(),
            None,
        );
        let dialog = dialog.safe().undo(Undo::HeadMove { mode: "--keep" });
        self.open_dialog(dialog, ctx);
    }

    /// Esc: takes back what is ticked, if anything (`false` closes the page).
    pub(super) fn cherry_plan_back(&mut self) -> bool {
        self.cherry_plan_state()
            .is_some_and(|s| !std::mem::take(&mut s.chosen).is_empty())
    }

    pub(super) fn cherry_plan_ui(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let branches = self.insight_branches();
        let tips = self.insight_tips();
        let selected = self.cherry_plan_selected();
        let ready = !self.is_busy() && self.cherry_plan_operation().is_some();
        let Some(view) = self.insights.as_mut() else {
            return;
        };
        let table = view.table;
        let state = &mut view.cherry_plan;
        view::controls(ui, state, &branches, selected.as_deref(), acts);
        match common::slot_state(ui, &state.plan, text("cherry-plan-what")) {
            SlotState::Retry => {
                acts.push(Action::Insights(InsightsAct::Reload));
                return;
            }
            SlotState::Waiting => return,
            SlotState::Ready => {}
        }
        if let Some(plan) = state.plan.ready_mut().filter(|_| !tips.is_empty()) {
            let picked = plan.commit.hash.clone();
            plan.provenance.check_tips(|name| match name {
                PICKED => Some(picked.clone()),
                name => tips.get(name).cloned(),
            });
        }
        egui::ScrollArea::vertical()
            .id_salt("cherry-plan")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                view::plan(ui, state, table, acts);
                result::command(ui, state, acts);
                result::rehearsal(ui, state, ready, acts);
            });
    }
}
