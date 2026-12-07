//! A job lost before it ran (its queue refused it, or it panicked) still answers (#195): what
//! waited for it is let go of, and the status line or the view says why.

use crate::repo::messages::record_rejected_jobs;
use crate::repo::{DiffKey, DiffView, Msg, RepoTab};

/// What a lost job says, as `record_rejected_jobs` makes it fail.
const LOST: &str = "recorded queue rejection";

fn tab(ctx: &egui::Context) -> RepoTab {
    RepoTab::new_deferred("/nonexistent/lost-jobs".into(), ctx)
}

/// Hands what `jobs` answer to the tab, as its channel would.
fn deliver(tab: &mut RepoTab, jobs: Vec<Box<dyn FnOnce() -> Msg + Send>>, ctx: &egui::Context) {
    for job in jobs {
        tab.handle(job(), ctx);
    }
}

fn said(tab: &RepoTab, what: &str) -> bool {
    tab.status
        .as_ref()
        .is_some_and(|n| n.raw().0.contains(what))
}

#[test]
fn a_status_read_that_failed_or_was_lost_does_not_keep_staging_waiting() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    let ((), jobs) = record_rejected_jobs(|| tab.reload_status(&ctx));
    assert_eq!(jobs.len(), 1);
    assert_ne!(tab.work_pending, 0, "a read is on its way");
    deliver(&mut tab, jobs, &ctx);
    assert_eq!(
        tab.work_pending, 0,
        "a read lost before it ran stays pending"
    );
    assert!(said(&tab, LOST));
    // One that ran and failed is answered too.
    let ((), jobs) = crate::repo::messages::record_jobs(|| tab.reload_status(&ctx));
    drop(jobs);
    let read = tab.work_pending;
    tab.handle(Msg::Status(read, Err("not a repository".into())), &ctx);
    assert_eq!(tab.work_pending, 0, "a failed read stays pending");
}

#[test]
fn a_diff_read_lost_before_it_ran_shows_why() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.diff = Some(DiffView::new(DiffKey::Commit {
        hash: "abc".to_owned(),
        path: "a.rs".to_owned(),
    }));
    let ((), jobs) = record_rejected_jobs(|| tab.refresh_diff(&ctx));
    assert!(!jobs.is_empty());
    deliver(&mut tab, jobs, &ctx);
    let view = tab.diff.as_ref();
    assert!(
        view.is_some_and(|v| v.data_request == v.request),
        "the diff waits for a read that never comes"
    );
    assert!(view.is_some_and(|v| matches!(&v.data, Some(Err(e)) if e.contains(LOST))));
}

#[test]
fn an_operation_whose_check_was_lost_before_it_ran_lets_the_slot_go() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    let plan = crate::repo::fold::Plan {
        target: crate::git::RebaseCommit {
            hash: "a".repeat(40),
            summary: "older".into(),
            ..Default::default()
        },
        after: Vec::new(),
        pushed: Vec::new(),
        root: false,
        head: "b".repeat(40),
        branch: "main".into(),
        staged: 1,
        keep_fixup: false,
    };
    let ((), jobs) = record_rejected_jobs(|| tab.run_fold(plan, &ctx));
    assert_eq!(jobs.len(), 1, "what is going on is checked first");
    assert!(tab.busy_op.is_some());
    deliver(&mut tab, jobs, &ctx);
    assert!(
        tab.busy_op.is_none(),
        "a check lost before it ran kept every operation of the tab waiting"
    );
    assert!(said(&tab, LOST));
}
