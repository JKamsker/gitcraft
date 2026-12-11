//! Who commits are made as (#195): a reload reads it too, and `reload_identity` reads it again
//! when the profile's author changes. Whichever read was asked for last is shown, whichever
//! answers last.

use std::time::Instant;

use crate::git;
use crate::repo::messages::record_jobs;
use crate::repo::{Msg, RepoTab};

type Job = Box<dyn FnOnce() -> Msg + Send>;

/// A repository with one commit, made by `name`.
fn repo(name: &str) -> Result<tempfile::TempDir, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path();
    git::run(Some(path), &["init", "-q"])?;
    git::run(Some(path), &["config", "user.email", "t@t"])?;
    named(path, name)?;
    git::run(Some(path), &["commit", "-q", "--allow-empty", "-m", "base"])?;
    Ok(dir)
}

/// The author changes (as with another profile).
fn named(path: &std::path::Path, name: &str) -> Result<(), String> {
    git::run(Some(path), &["config", "user.name", name]).map(|_| ())
}

/// A tab shown, so that its reads are submitted (and recorded).
fn tab(path: &std::path::Path, ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred(path.to_path_buf(), ctx);
    tab.life.shown(Instant::now());
    tab
}

/// The one job `work` submits.
fn one(jobs: Vec<Job>) -> Result<Job, String> {
    assert_eq!(jobs.len(), 1, "one read");
    jobs.into_iter().next().ok_or_else(|| "nothing read".into())
}

/// Hands `msg` to the tab; what it starts on its way is recorded, never run.
fn deliver(tab: &mut RepoTab, ctx: &egui::Context, msg: Msg) {
    record_jobs(|| tab.handle(msg, ctx));
}

/// Runs the read of a reload's jobs (the first it submits; the others are dropped), as it
/// would have read the repository at that moment.
fn reloaded(jobs: Vec<Job>) -> Result<Msg, String> {
    let job = jobs.into_iter().next().ok_or("nothing read")?;
    match job() {
        Msg::Loaded(Ok(loaded)) => Ok(Msg::Loaded(Ok(loaded))),
        Msg::Loaded(Err(e)) => Err(e),
        _ => Err("not a reload".into()),
    }
}

#[test]
fn an_older_identity_read_answering_last_does_not_replace_a_newer_one() -> Result<(), String> {
    let dir = repo("first")?;
    let ctx = egui::Context::default();
    let mut tab = tab(dir.path(), &ctx);
    let (_, jobs) = record_jobs(|| tab.reload_identity(&ctx));
    let older = one(jobs)?();
    named(dir.path(), "second")?;
    let (_, jobs) = record_jobs(|| tab.reload_identity(&ctx));
    let newer = one(jobs)?();
    deliver(&mut tab, &ctx, newer);
    deliver(&mut tab, &ctx, older);
    assert_eq!(tab.identity.name, "second");
    Ok(())
}

#[test]
fn a_reload_and_an_identity_read_show_whichever_was_asked_for_last() -> Result<(), String> {
    let dir = repo("first")?;
    let ctx = egui::Context::default();
    let mut tab = tab(dir.path(), &ctx);
    // A reload is reading when the profile's author changes: its identity is the older.
    let (_, jobs) = record_jobs(|| tab.reload(&ctx));
    let reload = reloaded(jobs)?;
    named(dir.path(), "second")?;
    let (_, jobs) = record_jobs(|| tab.reload_identity(&ctx));
    let identity = one(jobs)?();
    deliver(&mut tab, &ctx, identity);
    deliver(&mut tab, &ctx, reload);
    assert!(!tab.loading, "the reload was taken in");
    assert_eq!(tab.identity.name, "second", "the reload put the older back");
    // An identity read answering after a reload started since: the reload's is the newer.
    let (_, jobs) = record_jobs(|| tab.reload_identity(&ctx));
    let identity = one(jobs)?();
    named(dir.path(), "third")?;
    let (_, jobs) = record_jobs(|| tab.reload(&ctx));
    let reload = reloaded(jobs)?;
    deliver(&mut tab, &ctx, reload);
    deliver(&mut tab, &ctx, identity);
    assert_eq!(
        tab.identity.name, "third",
        "the identity read put the older back"
    );
    Ok(())
}
