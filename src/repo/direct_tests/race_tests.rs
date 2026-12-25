//! Answers that come in an order nobody waits for (#195): a sign-in refused during a reload, the
//! machine lost with reads on their way, two tabs of one repository, a tab closed while its
//! operation runs.

use super::*;
use crate::repo::messages::{Msg, record_jobs, record_rejected_jobs};
use crate::repo::running::Waiter;
use crate::repo::{Refresh, RepoTab};
use std::time::{Duration, Instant};

const SOON: Duration = Duration::from_secs(30);

fn done(label: &str, result: Result<String, String>) -> Msg {
    Msg::OpDone {
        label: label.to_owned(),
        result,
        refresh: Refresh::Status,
        kind: OpKind::plain(),
        quiet: false,
        stopped: 0,
    }
}

fn settle(tab: &mut RepoTab, ctx: &egui::Context) -> Result<(), String> {
    let until = Instant::now() + SOON;
    while tab.loading || tab.reload_again || tab.busy_op.is_some() {
        if Instant::now() > until {
            return Err(format!("never settled: {:?}", tab.status.as_deref()));
        }
        tab.poll(ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// The reload started before the refusal answers after it: the tab still says a sign-in is
/// needed, has forgotten the refused credentials, and is neither busy nor loading.
#[test]
fn a_sign_in_refused_during_a_reload_is_still_said_once_the_reload_is_in() {
    let dir = repo("refused-sign-in");
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.clone(), &ctx);
    tab.life.shown(Instant::now());
    let ((), mut reload) = record_jobs(|| tab.reload(&ctx));
    tab.set_credentials(git::Credentials {
        username: "typed".into(),
        password: "wrong".into(),
        scope: None,
    });
    tab.busy_op = Some("Fetch".into());
    tab.waiting.push_back(Waiter::Push);
    let refused = "fatal: Authentication failed for 'https://example.invalid/r.git/'";
    record_jobs(|| tab.handle(done("Fetch", Err(refused.into())), &ctx));
    assert!(tab.loading, "the reload is still on its way");
    assert!(tab.busy_op.is_none() && tab.waiting.is_empty());
    let said = tab.status.as_deref().cloned();
    let answer = reload.remove(0)();
    record_jobs(|| tab.handle(answer, &ctx));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!tab.loading && tab.load_error.is_none());
    assert!(tab.history.iter().any(|c| c.summary == "base"));
    assert!(tab.credentials.is_none());
    assert!(tab.busy_op.is_none());
    assert_eq!(tab.status.as_deref().cloned(), said);
    let (text, failed) = said.unwrap_or_default();
    assert!(
        failed && text.contains(crate::i18n::text("repo-core-2806")),
        "why, and that signing in is due: {text}"
    );
    assert!(text.contains("Push"), "names what was not run: {text}");
}

/// The connection to the machine is lost with several reads waiting for it: each fails, in
/// whatever order, nothing stays loading, and all of it can be asked again.
#[test]
fn a_machine_lost_with_reads_on_their_way_leaves_nothing_waiting() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("ssh://nowhere.invalid/r".into(), &ctx);
    tab.life.shown(Instant::now());
    tab.diff = Some(DiffView::new(DiffKey::Commit {
        hash: "abc".into(),
        path: "a.rs".into(),
    }));
    for round in 0..2 {
        let ((), jobs) = record_rejected_jobs(|| {
            tab.reload(&ctx);
            tab.reload_status(&ctx);
            tab.refresh_diff(&ctx);
        });
        assert!(jobs.len() >= 3, "round {round}: {}", jobs.len());
        assert!(tab.loading && tab.work_pending != 0);
        let answers: Vec<Msg> = jobs.into_iter().map(|job| job()).collect();
        record_jobs(|| {
            for answer in answers.into_iter().rev() {
                tab.handle(answer, &ctx);
            }
        });
        assert!(!tab.loading && tab.work_pending == 0, "round {round}");
        assert!(tab.load_error.is_some());
        let shown = tab.diff.as_ref().map(|v| v.data_request == v.request);
        assert_eq!(shown, Some(true), "the diff says why instead of waiting");
        assert!(tab.busy_op.is_none());
    }
}

/// Two tabs of one repository refresh together, over and over, while one of them commits: both
/// end up with what is there last.
#[test]
fn two_tabs_of_one_repository_refreshing_together_agree() -> Result<(), String> {
    let dir = repo("two-tabs");
    let ctx = egui::Context::default();
    let mut tabs = [(); 2].map(|()| {
        let mut tab = RepoTab::new_deferred(dir.clone(), &ctx);
        tab.life.shown(Instant::now());
        tab
    });
    for i in 0..5 {
        for tab in &mut tabs {
            tab.refresh(&ctx);
        }
        tabs[0].run_ops(
            "Commit",
            ops(&[&["commit", "-q", "--allow-empty", "-m", &format!("c{i}")]]),
            Refresh::All,
            OpKind::plain(),
            &ctx,
        );
        for tab in &mut tabs {
            tab.refresh(&ctx);
            tab.poll(&ctx);
        }
        settle(&mut tabs[0], &ctx)?;
    }
    // The other tab's folder watching would say so: here, it is told.
    tabs[1].refresh(&ctx);
    let head = git::head(&dir);
    for tab in &mut tabs {
        settle(tab, &ctx)?;
        assert_eq!(tab.refs.head, head);
        assert_eq!(tab.history.len(), 6);
        assert!(tab.load_error.is_none());
    }
    for tab in tabs {
        tab.close_and_wait(SOON)?;
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// A tab closed while its operation runs: the operation's process is stopped, and the
/// repository's next operation, from another tab, isn't held up behind it.
#[cfg(unix)]
#[test]
fn closing_a_tab_during_its_operation_lets_another_tab_go_on() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let dir = repo("close-mid-op");
    let ctx = egui::Context::default();
    let (ssh, started) = (dir.join("hang.sh"), dir.join("started"));
    let script = format!("#!/bin/sh\n: > '{}'\nexec sleep 60\n", started.display());
    std::fs::write(&ssh, script).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    let hang = format!("core.sshCommand='{}'", ssh.display());
    let mut closing = RepoTab::new_deferred(dir.clone(), &ctx);
    closing.run_ops(
        "Fetch",
        ops(&[&["-c", &hang, "fetch", "ssh://example.invalid/r.git"]]),
        Refresh::Status,
        OpKind::plain(),
        &ctx,
    );
    let until = Instant::now() + SOON;
    while !started.exists() {
        if Instant::now() > until {
            return Err("the fetch never started".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut other = RepoTab::new_deferred(dir.clone(), &ctx);
    other.run_ops(
        "Tag",
        ops(&[&["tag", "after"]]),
        Refresh::Status,
        OpKind::plain(),
        &ctx,
    );
    // Ends only once the job, and the process it waited for, is gone.
    closing.close_and_wait(SOON)?;
    settle(&mut other, &ctx)?;
    let tags = git::run(Some(&dir), &["tag"])?;
    other.close_and_wait(SOON)?;
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(tags.trim(), "after");
    Ok(())
}
