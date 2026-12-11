//! The commits read for the interactive rebase editor (#195): only the read asked for last
//! opens the editor or reports, whichever read answers last.

use crate::git;
use crate::repo::messages::record_jobs;
use crate::repo::{Msg, RepoTab};

/// A repository with three commits: `base`, `one` and `two`.
fn repo() -> Result<tempfile::TempDir, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path();
    git::run(Some(path), &["init", "-q"])?;
    git::run(Some(path), &["config", "user.name", "t"])?;
    git::run(Some(path), &["config", "user.email", "t@t"])?;
    for message in ["base", "one", "two"] {
        git::run(
            Some(path),
            &["commit", "-q", "--allow-empty", "-m", message],
        )?;
    }
    Ok(dir)
}

/// Asks for the commits after `onto`, and returns the read's answer (run, not delivered).
fn ask(tab: &mut RepoTab, ctx: &egui::Context, onto: &str) -> Result<Msg, String> {
    let ((), jobs) = record_jobs(|| tab.interactive_rebase(onto.into(), onto.into(), ctx));
    assert_eq!(jobs.len(), 1, "one read of the commits");
    let job = jobs.into_iter().next().ok_or("no read of the commits")?;
    Ok(job())
}

/// The commits the editor lists, from the oldest.
fn listed(tab: &RepoTab) -> Option<(String, Vec<String>)> {
    let editor = tab.rebase.as_ref()?;
    let summaries = editor.entries.iter().map(|e| e.commit.summary.clone());
    Some((editor.onto_label.clone(), summaries.collect()))
}

#[test]
fn an_older_read_answering_last_does_not_replace_the_newer_editor() -> Result<(), String> {
    let dir = repo()?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.path().to_path_buf(), &ctx);
    let older = ask(&mut tab, &ctx, "HEAD~2")?;
    let newer = ask(&mut tab, &ctx, "HEAD~1")?;
    tab.handle(newer, &ctx);
    let opened = listed(&tab);
    tab.handle(older, &ctx);
    assert_eq!(opened, Some(("HEAD~1".into(), vec!["two".into()])));
    assert_eq!(listed(&tab), opened, "the older read replaced the editor");
    Ok(())
}

#[test]
fn an_older_read_answering_first_opens_nothing() -> Result<(), String> {
    let dir = repo()?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.path().to_path_buf(), &ctx);
    let older = ask(&mut tab, &ctx, "HEAD~2")?;
    let newer = ask(&mut tab, &ctx, "HEAD~1")?;
    tab.handle(older, &ctx);
    assert!(tab.rebase.is_none(), "an editor no longer asked for opened");
    tab.handle(newer, &ctx);
    assert_eq!(listed(&tab), Some(("HEAD~1".into(), vec!["two".into()])));
    Ok(())
}

#[test]
fn an_older_read_that_failed_or_found_nothing_says_nothing() -> Result<(), String> {
    let dir = repo()?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.path().to_path_buf(), &ctx);
    // Nothing after HEAD, and no such commit: each alone would say so in the status line.
    let empty = ask(&mut tab, &ctx, "HEAD")?;
    let failed = ask(&mut tab, &ctx, "no-such-ref")?;
    let newer = ask(&mut tab, &ctx, "HEAD~1")?;
    tab.handle(newer, &ctx);
    tab.handle(empty, &ctx);
    tab.handle(failed, &ctx);
    assert!(
        tab.status.is_none(),
        "{:?}",
        tab.status.as_ref().map(|n| n.raw())
    );
    assert_eq!(listed(&tab), Some(("HEAD~1".into(), vec!["two".into()])));
    // The last read asked for still reports what it found.
    let empty = ask(&mut tab, &ctx, "HEAD")?;
    tab.handle(empty, &ctx);
    assert!(tab.status.as_ref().is_some_and(|n| n.raw().1));
    Ok(())
}
