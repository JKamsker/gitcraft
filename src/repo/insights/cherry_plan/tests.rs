//! The planner in a tab: a real repository's plan, ticked, rehearsed and picked.

use std::time::{Duration, Instant};

use super::*;
use crate::git::fixture::Repo;
use crate::repo::insights::tests::{awake, draw};

impl crate::repo::insights::context::namespace_tests::Fixture for State {
    fn seed(&mut self) {
        use crate::repo::insights::context::namespace_tests::seed_slot;
        seed_slot(&mut self.plan);
        seed_slot(&mut self.rehearsal);
    }
    fn assert_retired(&self) {
        use crate::repo::insights::context::namespace_tests::assert_slot_retired;
        assert_slot_retired(&self.plan);
        assert_slot_retired(&self.rehearsal);
        assert!(self.running.is_none());
    }
}

fn state(tab: &RepoTab) -> Result<&State, String> {
    let view = tab.insights.as_ref().ok_or("no page")?;
    Ok(&view.cherry_plan)
}

fn picks(tab: &RepoTab) -> Result<Vec<String>, String> {
    let plan = state(tab)?.plan.ready().ok_or("no plan")?;
    Ok(tab.insight_drafts.plan.picks(plan))
}

fn current(tab: &RepoTab) -> Result<Option<&Rehearsal>, String> {
    Ok(state(tab)?.current(&tab.insight_drafts.plan))
}

/// Takes in background work until `done` holds, drawing the page each time.
fn wait(tab: &mut RepoTab, ctx: &egui::Context, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !state(tab).is_ok_and(&done) {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(10));
        tab.poll(ctx);
        draw(tab, ctx, 1200.0);
    }
}

fn tab(repo: &Repo, ctx: &egui::Context) -> Result<RepoTab, String> {
    crate::theme::install_fonts(ctx);
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), ctx);
    tab.refs.head = repo.rev("HEAD")?;
    tab.refs.current = Some("main".into());
    Ok(tab)
}

#[test]
fn a_choice_is_rehearsed_and_then_offered_for_the_branch_checked_out() -> Result<(), String> {
    let repo = Repo::new("plan-tab")?;
    repo.commit("base", &[("b.txt", Some("b\n"))])?;
    repo.git(&["checkout", "-q", "-b", "feature"])?;
    let needed = repo.commit("needed", &[("b.txt", Some("b2\n"))])?;
    let other = repo.commit("other", &[("o.txt", Some("o\n"))])?;
    let picked = repo.commit("picked", &[("b.txt", Some("b3\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    let ctx = egui::Context::default();
    let mut tab = tab(&repo, &ctx)?;
    tab.apply(act(Act::Open(picked.clone())), &ctx);
    assert_eq!(
        tab.insights.as_ref().map(|v| v.kind),
        Some(Kind::CherryPlan)
    );
    wait(&mut tab, &ctx, |s| s.plan.ready().is_some());
    let plan = state(&tab)?.plan.ready().ok_or("no plan")?;
    assert_eq!(
        (plan.target.as_str(), plan.earlier.len()),
        ("refs/heads/main", 2)
    );
    // Nothing is ticked by itself, and nothing rehearsed is nothing to pick.
    assert_eq!(picks(&tab)?, std::slice::from_ref(&picked));
    assert!(tab.cherry_plan_operation().is_none());

    tab.apply(act(Act::Rehearse), &ctx);
    assert!(tab.rehearsing_picks());
    wait(&mut tab, &ctx, |s| s.running.is_none());
    let done = current(&tab)?.ok_or("no rehearsal")?;
    assert!(matches!(done.outcome, Outcome::Stopped { step: 1, .. }));
    assert!(tab.cherry_plan_operation().is_none());

    // Another choice: the rehearsal is no longer of it.
    tab.apply(act(Act::ChooseAll(true)), &ctx);
    assert!(current(&tab)?.is_none());
    assert_eq!(picks(&tab)?, [needed.clone(), picked.clone()]);
    tab.apply(act(Act::Toggle(other.clone())), &ctx);
    assert_eq!(
        picks(&tab)?,
        [needed.clone(), other.clone(), picked.clone()]
    );
    tab.apply(act(Act::Toggle(other)), &ctx);
    tab.apply(act(Act::Rehearse), &ctx);
    wait(&mut tab, &ctx, |s| s.running.is_none());
    draw(&mut tab, &ctx, 600.0);
    tab.apply(Action::Insights(InsightsAct::ToggleTable), &ctx);
    draw(&mut tab, &ctx, 1200.0);
    let (operation, landed) = tab.cherry_plan_operation().ok_or("nothing to pick")?;
    assert_eq!(landed, [needed.clone(), picked.clone()]);
    let head = repo.rev("main")?;
    let expected = OperationPlan::default()
        .expect_symref("HEAD", "refs/heads/main")
        .expect_ref_at("HEAD", &head)
        .git(&["cherry-pick", &needed, &picked]);
    assert_eq!(operation.encode(), expected.encode());
    // Asked, not done.
    tab.busy_op = None;
    tab.loading = false;
    tab.apply(act(Act::Pick), &ctx);
    assert!(!tab.is_busy() && matches!(*tab.dialog, Some(Dialog::Confirm { .. })));
    assert_eq!(repo.rev("main")?, head);

    // Another branch at the same commit isn't the one it was planned for.
    tab.refs.current = Some("other".into());
    assert!(tab.cherry_plan_operation().is_none());
    tab.refs.current = Some("main".into());
    assert!(tab.cherry_plan_operation().is_some());
    // The branch moved since: it is no longer what was rehearsed.
    tab.refs.head = picked.clone();
    assert!(tab.cherry_plan_operation().is_none());
    // The page closes when a commit is looked at; opened again, the ticks are there.
    tab.apply(Action::Insights(InsightsAct::Close), &ctx);
    tab.apply(Action::Insights(InsightsAct::Open(Kind::CherryPlan)), &ctx);
    wait(&mut tab, &ctx, |s| s.plan.ready().is_some());
    assert_eq!(picks(&tab)?, [needed.clone(), picked.clone()]);
    // Of another commit, nothing is ticked, nor when it is asked of the first again.
    let next = repo.git(&["commit-tree", "-p", &picked, "-m", "next", "feature^{tree}"])?;
    for commit in [next.trim(), &picked] {
        tab.apply(act(Act::Open(commit.to_owned())), &ctx);
        wait(&mut tab, &ctx, |s| {
            s.plan.ready().is_some_and(|p| p.commit.hash == commit)
        });
        assert_eq!(picks(&tab)?, [commit]);
    }
    tab.apply(act(Act::Toggle(needed)), &ctx);
    // Esc takes back the choice, then closes the page.
    tab.apply(Action::Insights(InsightsAct::Back), &ctx);
    assert!(tab.insight_drafts.plan.chosen.is_empty());
    tab.apply(Action::Insights(InsightsAct::Back), &ctx);
    assert!(tab.insights.is_none());
    Ok(())
}

#[test]
fn closing_the_page_stops_the_rehearsal() -> Result<(), String> {
    let repo = Repo::new("plan-tab-stop")?;
    repo.commit("base", &[("b.txt", Some("b\n"))])?;
    repo.git(&["checkout", "-q", "-b", "feature"])?;
    let picked = repo.commit("picked", &[("n.txt", Some("n\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    let ctx = egui::Context::default();
    let mut tab = tab(&repo, &ctx)?;
    tab.apply(act(Act::Open(picked)), &ctx);
    wait(&mut tab, &ctx, |s| s.plan.ready().is_some());
    tab.insight_drafts.plan.command = Some("sleep 600".into());
    tab.apply(act(Act::Rehearse), &ctx);
    let stop = &state(&tab)?.running.as_ref().ok_or("not running")?.0;
    let stop = stop.clone();
    // Out of sight for long, the tab stays awake for it.
    tab.life
        .shown(Instant::now() - crate::repo::lifecycle::IDLE_AFTER);
    tab.background_tick();
    assert!(!tab.sleeping() && !stop.stopped());
    tab.apply(Action::Insights(InsightsAct::Close), &ctx);
    assert!(stop.stopped() && !tab.rehearsing_picks());
    // Its worktree goes with it.
    let start = Instant::now();
    while repo.worktree_count()? > 1 || repo.scratch_left() > 0 {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[test]
fn a_rehearsal_outlives_reading_the_repository_again() -> Result<(), String> {
    let repo = Repo::new("plan-tab-refresh")?;
    repo.commit("base", &[("b.txt", Some("b\n"))])?;
    repo.git(&["checkout", "-q", "-b", "feature"])?;
    let other = repo.commit("other", &[("o.txt", Some("o\n"))])?;
    let picked = repo.commit("picked", &[("n.txt", Some("n\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    let ctx = egui::Context::default();
    let mut tab = tab(&repo, &ctx)?;
    awake(&mut tab, &ctx);
    tab.apply(act(Act::Open(picked.clone())), &ctx);
    wait(&mut tab, &ctx, |s| s.plan.ready().is_some());
    // All that are suggested come to what is ticked already.
    tab.apply(act(Act::Toggle(other.clone())), &ctx);
    tab.apply(act(Act::ChooseAll(true)), &ctx);
    assert_eq!(picks(&tab)?, [other, picked]);
    tab.insight_drafts.plan.command = Some(" git --version ".into());
    tab.apply(act(Act::Rehearse), &ctx);
    let running = state(&tab)?.running.as_ref().ok_or("not running")?;
    let stop = running.0.clone();
    // The window has the focus back: the plan stays in sight, and the rehearsal goes on.
    tab.refresh_on_focus(&ctx);
    assert!(!stop.stopped() && tab.rehearsing_picks());
    assert!(state(&tab)?.plan.ready().is_some());
    wait(&mut tab, &ctx, |s| s.running.is_none());
    assert!(current(&tab)?.is_some_and(|r| r.tested.is_some()));
    tab.refresh_on_focus(&ctx);
    draw(&mut tab, &ctx, 1200.0);
    wait(&mut tab, &ctx, |s| !s.plan.loading);
    assert!(current(&tab)?.is_some());
    // It is of the command that was run, and of no other.
    tab.insight_drafts.plan.command = Some("git --version".into());
    assert!(current(&tab)?.is_some());
    tab.insight_drafts.plan.command = Some("git --help".into());
    assert!(current(&tab)?.is_none());
    // Another repository's page has nothing of it.
    tab.path = "/nonexistent/elsewhere".into();
    tab.sync_insights_context(&ctx);
    assert!(state(&tab)?.rehearsal.value.is_none());
    Ok(())
}

#[test]
fn a_commit_that_isnt_there_fails_with_its_reason() -> Result<(), String> {
    let repo = Repo::new("plan-tab-none")?;
    repo.commit("base", &[("b.txt", Some("b\n"))])?;
    let ctx = egui::Context::default();
    let mut tab = tab(&repo, &ctx)?;
    tab.apply(act(Act::Open("nowhere".into())), &ctx);
    wait(&mut tab, &ctx, |s| s.plan.error().is_some());
    draw(&mut tab, &ctx, 1200.0);
    Ok(())
}

/// The read of a plan, lost before it ran, is no longer waited for: the page says why, and the
/// test command it would have read is asked for again.
#[test]
fn a_lost_plan_read_says_why_and_can_be_retried() -> Result<(), String> {
    let repo = Repo::new("plan-tab-lost")?;
    repo.commit("base", &[("b.txt", Some("b\n"))])?;
    let ctx = egui::Context::default();
    let mut tab = tab(&repo, &ctx)?;
    let open = |tab: &mut RepoTab, ctx: &egui::Context| {
        tab.apply(act(Act::Open("HEAD".into())), ctx);
    };
    assert!(crate::repo::messages::lose_jobs(&mut tab, &ctx, open) > 0);
    assert!(state(&tab)?.plan.error().is_some());
    assert!(tab.insight_drafts.plan.command.is_none());
    Ok(())
}
