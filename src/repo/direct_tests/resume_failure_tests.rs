//! A tab shown again after it was suspended selects the commit and opens the diff it showed
//! once it has read the repository again (#195). When that read fails there is no history to
//! select the commit in: the place waits for the next read that succeeds.

use std::time::{Duration, Instant};

use super::IDLE_AFTER;
use crate::git;
use crate::repo::messages::{record_jobs, record_rejected_jobs};
use crate::repo::{DiffKey, DiffView, RepoTab};

fn settle(tab: &mut RepoTab, ctx: &egui::Context, what: &str, done: &dyn Fn(&RepoTab) -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done(tab) {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        tab.poll(ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn read(tab: &RepoTab) -> bool {
    tab.history.len() == 2 && !tab.loading && !tab.counting_worktrees
}

#[test]
fn a_failed_read_after_resuming_keeps_the_place_for_the_next_read() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path();
    git::run(Some(path), &["init", "-q"])?;
    git::run(Some(path), &["config", "user.name", "t"])?;
    git::run(Some(path), &["config", "user.email", "t@t"])?;
    for message in ["one", "two"] {
        git::run(
            Some(path),
            &["commit", "-q", "--allow-empty", "-m", message],
        )?;
    }
    let first = git::run(Some(path), &["rev-parse", "HEAD~1"])?
        .trim()
        .to_owned();
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(path.to_path_buf(), &ctx);
    tab.start_deferred(&ctx);
    settle(&mut tab, &ctx, "the first read", &read);
    tab.goto(&first, &ctx);
    let key = DiffKey::Commit {
        hash: first.clone(),
        path: "f.txt".into(),
    };
    tab.diff = Some(DiffView::new(key.clone()));
    settle(&mut tab, &ctx, "what the commit's detail reads", &|t| {
        t.tx.all_answered(t.life.taken)
    });
    tab.life.shown_at = Instant::now() - IDLE_AFTER * 2;
    tab.background_tick();
    assert!(tab.sleeping(), "suspended");

    // Shown again, and the read fails (its queue refuses it).
    let ((), jobs) = record_rejected_jobs(|| tab.shown_now(&ctx));
    for job in jobs {
        let msg = job();
        record_jobs(|| tab.handle(msg, &ctx));
    }
    assert!(tab.load_error.is_some(), "the read failed");
    assert!(!tab.opening(), "the failure shows, not the opening screen");
    assert_eq!(tab.resume_select.as_deref(), Some(first.as_str()));
    assert!(tab.diff.is_none(), "the diff opened without the commit");

    // Suspended again before any read succeeded: the place is still that one.
    tab.life.shown_at = Instant::now() - IDLE_AFTER * 2;
    tab.background_tick();
    assert!(tab.sleeping(), "suspended again");
    assert_eq!(tab.resume_select.as_deref(), Some(first.as_str()));

    // Shown, and read this time.
    tab.shown_now(&ctx);
    settle(&mut tab, &ctx, "the read after resuming", &read);
    assert_eq!(tab.selected_hash().as_deref(), Some(first.as_str()));
    assert_eq!(tab.diff.as_ref().map(|d| &d.key), Some(&key));
    assert!(tab.resume_select.is_none() && tab.resume_diff.is_none());
    Ok(())
}

/// Shown again, a stash that was selected has its detail read, as when it is clicked.
#[test]
fn a_stash_selected_before_a_suspend_is_read_again() {
    let ctx = egui::Context::default();
    let mut tab = crate::repo::RepoTab::new_deferred("/nonexistent/lazy-stash".into(), &ctx);
    let stash = crate::git::Stash {
        name: "stash@{0}".into(),
        hash: "5".repeat(40),
        base: "4".repeat(40),
        message: "kept".into(),
        author: "t".into(),
        email: "t@t".into(),
        time: 0,
        date: String::new(),
    };
    let commit = crate::git::Commit {
        hash: stash.hash.clone(),
        ..Default::default()
    };
    tab.commits = vec![commit.into()];
    tab.index = [(stash.hash.clone(), 0)].into_iter().collect();
    tab.stashes = vec![stash.clone()];
    tab.stash_view = Some(0);
    tab.selected = Some(0);
    tab.resume_select = Some(stash.hash.clone());
    let ((), jobs) = crate::repo::messages::record_jobs(|| tab.reopen_after_resume(&ctx));
    assert!(!jobs.is_empty(), "the detail is read");
    assert_eq!(tab.detail_hash.as_ref(), Some(&stash.hash));
    assert_eq!((tab.selected, tab.stash_view), (Some(0), Some(0)));
}
