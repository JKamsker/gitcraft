//! Moving a tab to another worktree while the diff, the pull requests and the CI dots of the one
//! before are being read (#195): their answers go to the view that asked, parked meanwhile.

use super::suspend_tests::tab;
use super::*;
use crate::repo::messages::{lose_jobs, record_jobs, record_rejected_jobs};
use crate::repo::{DiffKey, DiffView, RepoTab};

/// A view whose diff, pull requests and CI dots are on their way, and what those reads answer
/// (each lost before it ran), in the order they were asked for.
fn reading(ctx: &egui::Context) -> (RepoTab, Vec<Msg>) {
    let mut view = tab(ctx);
    // Elsewhere: a parked view whose folder is gone is let go of.
    view.path = "ssh://nowhere.invalid/one".into();
    view.life.shown(Instant::now());
    view.diff = Some(DiffView::new(DiffKey::Commit {
        hash: "abc".into(),
        path: "a.rs".into(),
    }));
    let ((), jobs) = record_rejected_jobs(|| {
        view.refresh_diff(ctx);
        view.load_ci(ctx);
        view.load_prs(ctx);
    });
    assert!(view.ci.loading && jobs.len() >= 3);
    (view, jobs.into_iter().map(|job| job()).collect())
}

fn waits_for_diff(view: &RepoTab) -> bool {
    view.diff
        .as_ref()
        .is_some_and(|v| v.data_request != v.request)
}

#[test]
fn answers_go_to_the_view_that_asked_and_not_to_the_one_shown() -> Result<(), String> {
    let _pause = crate::network::test_pause::set(Some(crate::network::Pause::Switch));
    let ctx = egui::Context::default();
    let (view, answers) = reading(&ctx);
    let sender = view.tx.clone();
    let mut next = RepoTab::new_deferred("ssh://nowhere.invalid/two".into(), &ctx);
    next.continue_from(&view);
    next.life.shown(Instant::now());
    let shown = next.prs.len();
    next.adopt_parked(Box::new(view));
    // Out of order, while the other worktree is shown.
    for answer in answers.into_iter().rev() {
        sender.send(answer).map_err(|e| e.to_string())?;
    }
    record_jobs(|| {
        next.poll_parked(&ctx);
        next.poll(&ctx);
    });
    assert!(next.diff.is_none() && next.prs.error().is_none() && next.ci.error.is_none());
    assert_eq!(next.prs.len(), shown);
    let parked = next
        .take_parked("ssh://nowhere.invalid/one".as_ref())
        .ok_or("the view was not parked")?;
    assert!(!waits_for_diff(&parked) && !parked.ci.loading);
    assert!(parked.prs.error().is_some() && parked.ci.error.is_some());
    Ok(())
}

/// Shown again before those answers are in: the diff is asked again, and only the newer answer
/// counts, whichever comes first.
#[test]
fn a_read_from_before_the_switch_does_not_replace_one_asked_after_it() -> Result<(), String> {
    let _pause = crate::network::test_pause::set(Some(crate::network::Pause::Switch));
    let ctx = egui::Context::default();
    let (view, before) = reading(&ctx);
    let mut next = RepoTab::new_deferred("ssh://nowhere.invalid/two".into(), &ctx);
    next.adopt_parked(Box::new(view));
    let mut view = next
        .take_parked("ssh://nowhere.invalid/one".as_ref())
        .ok_or("the view was not parked")?;
    record_jobs(|| view.resume(&ctx));
    let ((), after) = record_rejected_jobs(|| view.refresh_diff(&ctx));
    record_jobs(|| {
        for answer in before {
            view.handle(answer, &ctx);
        }
    });
    assert!(waits_for_diff(&view), "the older answer is not the diff's");
    assert!(!view.ci.loading, "the CI dots waited for theirs");
    for job in after {
        view.handle(job(), &ctx);
    }
    assert!(!waits_for_diff(&view));
    // Nothing is left that would keep the next read from starting.
    assert!(lose_jobs(&mut view, &ctx, RepoTab::load_ci) > 0);
    Ok(())
}
