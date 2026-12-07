//! Reads of the issues that answer late, or never (#195): only the refresh still awaited lets
//! the next one start, and a read lost before it ran, or to a suspend, is not waited for.

use std::time::Instant;

use super::*;
use crate::repo::Msg;
use crate::repo::lifecycle::IDLE_AFTER;
use crate::repo::messages::{record_jobs, record_rejected_jobs};

/// A tab whose branch `topic` was made for a tracker issue: reading it again uses the tab's
/// own channel, which a forge change does not replace.
fn tracker_tab(ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred("/nonexistent/issue-lost-answers".into(), ctx);
    let link = IssueLink {
        tracker: Some(crate::trackers::Identity {
            kind: crate::trackers::Kind::Jira,
            origin: "https://site.atlassian.net".into(),
            account: "me@example.org".into(),
            viewer: "account-id".into(),
            id: "123".into(),
            key: "APP-42".into(),
        }),
        title: "Fix".into(),
        url: "https://site.atlassian.net/browse/APP-42".into(),
        ..Default::default()
    };
    tab.issue_work.links.insert("topic".into(), link);
    tab
}

/// Hands what `jobs` answer to the tab, as its channel would, without starting what follows.
fn answer(tab: &mut RepoTab, jobs: Vec<Box<dyn FnOnce() -> Msg + Send>>, ctx: &egui::Context) {
    for job in jobs {
        let msg = job();
        drop(record_jobs(|| tab.handle(msg, ctx)));
    }
}

fn refresh(tab: &mut RepoTab, ctx: &egui::Context) -> Vec<Box<dyn FnOnce() -> Msg + Send>> {
    record_jobs(|| tab.refresh_issue("topic".into(), ctx)).1
}

#[test]
fn an_older_refresh_answering_late_does_not_let_a_newer_one_go() {
    let ctx = egui::Context::default();
    let mut tab = tracker_tab(&ctx);
    let mut older = Vec::new();
    recorded_refresh(issue(42, "Read before"), || older = refresh(&mut tab, &ctx));
    assert_eq!(older.len(), 1);
    // The forge changed: the issues are dropped, and the branch's is read again.
    tab.forge_issues_changed();
    assert_eq!(refresh(&mut tab, &ctx).len(), 1);
    answer(&mut tab, older, &ctx);
    assert!(
        tab.issue_work.refreshing.is_some(),
        "the older read let the newer one's go"
    );
    assert!(
        refresh(&mut tab, &ctx).is_empty(),
        "a third read started beside the newer one"
    );
}

#[test]
fn a_refresh_lost_before_it_ran_lets_the_next_one_start_and_says_why() {
    let ctx = egui::Context::default();
    let mut tab = tracker_tab(&ctx);
    let ((), jobs) = record_rejected_jobs(|| tab.refresh_issue("topic".into(), &ctx));
    assert_eq!(jobs.len(), 1);
    assert!(tab.issue_work.refreshing.is_some());
    answer(&mut tab, jobs, &ctx);
    assert!(
        tab.issue_work.refreshing.is_none(),
        "a read lost before it ran kept the card refreshing"
    );
    assert!(
        tab.status
            .as_ref()
            .is_some_and(|n| n.0.contains("recorded queue rejection"))
    );
}

#[test]
fn a_list_lost_before_it_ran_is_not_waited_for_in_the_picker() {
    let ctx = egui::Context::default();
    let mut tab = tracker_tab(&ctx);
    let ((), jobs) = record_rejected_jobs(|| {
        tab.open_issue_picker(Some(crate::trackers::Kind::Jira), &ctx);
    });
    assert_eq!(jobs.len(), 1);
    answer(&mut tab, jobs, &ctx);
    assert!(
        tab.issue_work.picker.as_ref().is_some_and(|p| !p.waiting()),
        "the picker waits for a list that never comes"
    );
}

#[test]
fn a_suspend_lets_go_of_the_reads_whose_answers_it_lost() {
    let ctx = egui::Context::default();
    let (mut tab, _lost) = record_jobs(|| {
        let mut tab = tracker_tab(&ctx);
        tab.life.shown(Instant::now());
        tab.refresh_issue("topic".into(), &ctx);
        tab.open_issue_picker(Some(crate::trackers::Kind::Jira), &ctx);
        tab
    });
    // A structural diff and a pull request's comparison on their way too.
    tab.structural_running = Some((1, 1));
    tab.structural_pending = true;
    tab.pr_selection_request = Some(1);
    tab.life.shown(Instant::now() - IDLE_AFTER * 2);
    tab.background_tick();
    assert!(tab.sleeping(), "an idle tab is suspended");
    assert!(
        tab.issue_work.refreshing.is_none(),
        "the card stays refreshing"
    );
    assert!(
        tab.issue_work.picker.as_ref().is_some_and(|p| !p.waiting()),
        "the picker waits for a list that never comes"
    );
    assert!(tab.structural_running.is_none() && !tab.structural_pending);
    assert!(tab.pr_selection_request.is_none());
}
