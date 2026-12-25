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

/// What was asked, kept by the tab while the page is closed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Choice {
    /// The commit to pick, as typed or taken from the graph.
    commit: String,
    /// The branch to pick it onto, as a full ref or `HEAD`.
    target: String,
    /// The test command; none before the repository's own was read.
    command: Option<String>,
    /// The earlier commits ticked, and the commit they are ticked for.
    chosen: BTreeSet<String>,
    chosen_for: String,
}

impl Choice {
    /// The test command to run, if one is given.
    fn command(&self) -> Option<&str> {
        let command = self.command.as_deref().map(str::trim);
        command.filter(|c| !c.is_empty())
    }

    /// The commits to pick, in order: those ticked, then the one asked for.
    fn picks(&self, plan: &Plan) -> Vec<String> {
        plan.earlier
            .iter()
            .map(|e| &e.commit.hash)
            .filter(|hash| self.chosen.contains(*hash))
            .chain([&plan.commit.hash])
            .cloned()
            .collect()
    }
}

/// What the view keeps.
#[derive(Default)]
pub(crate) struct State {
    plan: Slot<Plan>,
    rehearsal: Slot<Rehearsal>,
    running: Option<Running>,
}

impl State {
    pub(super) fn retire_repository(&mut self) {
        *self = Self::default();
    }

    /// The rehearsal shown, when it is of what is ticked now.
    fn current(&self, choice: &Choice) -> Option<&Rehearsal> {
        let plan = self.plan.ready()?;
        self.rehearsal.ready().filter(|r| {
            r.played.target == plan.target_tip
                && r.played.picks == choice.picks(plan)
                && r.played.command.as_deref() == choice.command()
        })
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
        let choice = &mut self.insight_drafts.plan;
        if choice.commit.trim().is_empty() {
            choice.commit = commit;
        }
        if choice.target.is_empty() {
            choice.target = target;
        }
        if choice.commit.is_empty() {
            return;
        }
        let (commit, target) = (choice.commit.trim().to_owned(), choice.target.clone());
        let ask_command = choice.command.is_none();
        let Some(state) = self.cherry_plan_state() else {
            return;
        };
        let same = |p: &Plan| p.target == target && p.commit.hash.starts_with(&commit);
        let request = if state.plan.ready().is_some_and(same) {
            state.plan.start()
        } else {
            state.plan.restart()
        };
        self.insight_then(
            ctx,
            move || {
                let command = ask_command
                    .then(|| git::test_command(&repo, git::DEFAULT_TEST).ok().flatten())
                    .flatten();
                Ok((plan(&repo, &commit, &target, &Limits::default()), command))
            },
            move |tab, answer, _| {
                let Some(state) = tab.insights.as_mut().map(|v| &mut v.cherry_plan) else {
                    return;
                };
                let (result, command) = match answer {
                    Ok(read) => read,
                    // Lost: the command wasn't read either, so it is asked for again.
                    Err(e) => {
                        state.plan.accept(request, Err(e));
                        return;
                    }
                };
                if !state.plan.accept(request, result) {
                    return;
                }
                let choice = &mut tab.insight_drafts.plan;
                if choice.command.is_none() {
                    choice.command = Some(command.unwrap_or_default());
                }
                if let Some(plan) = state.plan.ready() {
                    // Ticks for another commit aren't ones for this.
                    if choice.chosen_for != plan.commit.hash {
                        choice.chosen.clear();
                        choice.chosen_for.clone_from(&plan.commit.hash);
                    }
                    let there: BTreeSet<&str> = plan
                        .earlier
                        .iter()
                        .map(|e| e.commit.hash.as_str())
                        .collect();
                    choice.chosen.retain(|hash| there.contains(hash.as_str()));
                }
            },
        );
    }

    pub(super) fn cherry_plan_act(&mut self, act: Act, ctx: &egui::Context) {
        let choice = &mut self.insight_drafts.plan;
        match act {
            Act::Open(commit) => {
                choice.commit = commit;
                self.open_insights_at(Kind::CherryPlan, ctx, |_| {});
            }
            Act::Commit(commit) => {
                choice.commit = commit;
                self.cherry_plan_load(ctx);
            }
            Act::Target(target) => {
                choice.target = target;
                self.cherry_plan_load(ctx);
            }
            Act::Toggle(hash) => {
                if !choice.chosen.remove(&hash) {
                    choice.chosen.insert(hash);
                }
            }
            Act::ChooseAll(all) => {
                if !all {
                    choice.chosen.clear();
                }
                let plan = self.insights.as_ref().map(|v| &v.cherry_plan.plan);
                let plan = plan.and_then(|p| p.ready()).filter(|_| all);
                for earlier in plan.iter().flat_map(|p| &p.earlier) {
                    if earlier.suggested() {
                        choice.chosen.insert(earlier.commit.hash.clone());
                    }
                }
            }
            Act::Rehearse => self.cherry_plan_rehearse(ctx),
            Act::Stop => {
                let state = self.cherry_plan_state();
                if let Some(running) = state.and_then(|s| s.running.as_ref()) {
                    running.0.stop();
                }
            }
            Act::Pick => self.cherry_plan_pick(ctx),
        }
    }

    fn cherry_plan_rehearse(&mut self, ctx: &egui::Context) {
        let repo = self.path.clone();
        let choice = self.insight_drafts.plan.clone();
        let Some(state) = self.cherry_plan_state().filter(|s| s.running.is_none()) else {
            return;
        };
        let Some(plan) = state.plan.ready() else {
            return;
        };
        let what = Rehearse {
            target: plan.target_tip.clone(),
            picks: choice.picks(plan),
            command: choice.command().map(str::to_owned),
        };
        let stop = RunStop::default();
        state.running = Some(Running(stop.clone()));
        let request = state.rehearsal.restart();
        // Files the clone lacks may be fetched: what is checked out must be whole. The answer is
        // taken by its number alone, which outlives reading the repository again.
        self.then_or(
            ctx,
            false,
            Err,
            move || rehearse(&repo, &what, &stop),
            move |tab, result, ctx| {
                tab.sync_insights_context(ctx);
                if let Some(state) = tab.cherry_plan_state()
                    && state.rehearsal.accept(request, result)
                {
                    state.running = None;
                }
            },
        );
    }

    /// What was rehearsed, as an operation on the branch checked out: none unless that branch is
    /// the one it was planned for, and still where it was rehearsed.
    fn cherry_plan_operation(&self) -> Option<(OperationPlan, Vec<String>)> {
        let state = &self.insights.as_ref()?.cherry_plan;
        let rehearsal = state.current(&self.insight_drafts.plan)?;
        let Outcome::Clean { landed, .. } = &rehearsal.outcome else {
            return None;
        };
        let tip = &rehearsal.played.target;
        let branch = match &self.refs.current {
            Some(branch) => format!("refs/heads/{branch}"),
            None => String::new(),
        };
        let planned = &state.plan.ready()?.target;
        // Another branch may be at the same commit.
        let here = planned == "HEAD" || *planned == branch;
        if landed.is_empty() || !here || self.refs.head != *tip {
            return None;
        }
        let mut args = vec!["cherry-pick".to_owned()];
        args.extend(landed.iter().cloned());
        let plan = OperationPlan::default()
            .expect_symref("HEAD", &branch)
            .expect_ref_at("HEAD", tip)
            .git(&args);
        Some((plan, landed.clone()))
    }

    /// Whether what was rehearsed can be picked now; if not, what to do for it.
    fn cherry_plan_pickable(
        &self,
        tips: &std::collections::HashMap<String, String>,
    ) -> Result<(), &'static str> {
        if !self.is_busy() && self.cherry_plan_operation().is_some() {
            return Ok(());
        }
        let plan = self.insights.as_ref().map(|v| &v.cherry_plan.plan);
        let moved = plan.and_then(|p| p.ready()).is_some_and(|plan| {
            let tip = tips.get(git::short_ref(&plan.target));
            tip.is_some_and(|tip| *tip != plan.target_tip)
        });
        Err(text(if moved {
            "cherry-plan-pick-moved"
        } else {
            "cherry-plan-pick-elsewhere"
        }))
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
        !std::mem::take(&mut self.insight_drafts.plan.chosen).is_empty()
    }

    pub(super) fn cherry_plan_ui(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let branches = self.insight_branches();
        let tips = self.insight_tips();
        let selected = self.cherry_plan_selected();
        let pick = self.cherry_plan_pickable(&tips);
        let Some(view) = self.insights.as_mut() else {
            return;
        };
        let table = view.table;
        let state = &mut view.cherry_plan;
        let choice = &mut self.insight_drafts.plan;
        view::controls(ui, choice, &branches, selected.as_deref(), acts);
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
                view::plan(ui, state, choice, table, acts);
                result::command(ui, state, choice, acts);
                result::rehearsal(ui, state, choice, pick, acts);
            });
    }
}
