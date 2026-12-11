//! The CI explorer's reads answer only the request they were asked for (#195): runs, jobs or
//! a log asked for before the run or job shown changed (or before a newer read) never replace
//! what the newer read brought, whichever order they answer in, and the newer one applies.

use super::*;
use crate::repo::messages::record_jobs;

type Recorded = Box<dyn FnOnce() -> Msg + Send>;

fn project() -> Project {
    Project {
        forge: crate::forge::Forge::GitHub,
        host: "github.com".to_owned(),
        path: "owner/repo".to_owned(),
    }
}

fn run(id: u64, name: &str) -> Run {
    Run {
        id,
        name: name.to_owned(),
        number: id,
        state: CheckState::Passed,
        ..Run::default()
    }
}

fn builds(runs: &[(u64, &str)]) -> Builds {
    Builds {
        runs: runs
            .iter()
            .map(|&(id, n)| (project(), run(id, n)))
            .collect(),
        errors: vec![],
    }
}

fn job(id: u64, name: &str) -> Job {
    Job {
        id,
        name: name.to_owned(),
        state: CheckState::Passed,
        ..Job::default()
    }
}

/// A tab whose primary forge is GitHub, so the explorer reads the commit's runs.
fn tab(ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred("/nonexistent/ci-stale-replies".into(), ctx);
    tab.remotes = vec![crate::git::Remote {
        name: "origin".into(),
        url: "https://github.com/owner/repo".into(),
    }];
    tab.forge_remotes = vec![(
        "origin".into(),
        crate::forge::Hosting {
            forge: crate::forge::Forge::GitHub,
            host: "github.com".into(),
            path: "owner/repo".into(),
            web: "https://github.com".into(),
        },
    )];
    record_jobs(|| tab.take_forge_selection(false, ctx));
    tab
}

fn view(tab: &RepoTab) -> Result<&CiView, String> {
    tab.ci_view
        .as_ref()
        .ok_or_else(|| "the explorer is closed".to_owned())
}

/// Runs `work` without running the reads it starts; returns those reads.
fn recorded(work: impl FnOnce()) -> Vec<Recorded> {
    record_jobs(work).1
}

/// Hands `msg` to the tab as its channel would; returns the reads it started, not run.
fn deliver(tab: &mut RepoTab, msg: Msg, ctx: &egui::Context) -> Vec<Recorded> {
    recorded(|| tab.handle(msg, ctx))
}

/// The request and run of the one jobs read in `reads`, as the view awaits it (not run).
fn jobs_read(tab: &RepoTab, reads: &[Recorded]) -> Result<(u64, u64), String> {
    let v = view(tab)?;
    match (reads.len(), v.run) {
        (1, Some(run)) => Ok((v.request, run)),
        (n, run) => Err(format!("{n} reads for run {run:?}")),
    }
}

/// Opens the explorer on commit `abc` with runs 1 and 2 shown, run 1 selected and its jobs here.
fn shown(ctx: &egui::Context) -> Result<RepoTab, String> {
    let mut tab = tab(ctx);
    recorded(|| tab.open_ci("abc".to_owned(), None, ctx));
    let first = view(&tab)?.request;
    assert_ne!(first, 0, "the commit's runs are read");
    let reads = deliver(
        &mut tab,
        Msg::CiRuns(first, Ok(builds(&[(1, "one"), (2, "two")]))),
        ctx,
    );
    let (request, run) = jobs_read(&tab, &reads)?;
    assert_eq!((request, run), (first, 1));
    deliver(
        &mut tab,
        Msg::CiJobs(first, 1, Ok(vec![job(10, "build")])),
        ctx,
    );
    assert!(!view(&tab)?.loading);
    Ok(tab)
}

fn run_names(tab: &RepoTab) -> Vec<String> {
    let builds = tab
        .ci_view
        .as_ref()
        .and_then(|v| v.runs.as_ref()?.as_ref().ok());
    builds.map_or_else(Vec::new, |b| {
        b.runs.iter().map(|(_, r)| r.name.clone()).collect()
    })
}

fn job_names(tab: &RepoTab) -> Option<Vec<String>> {
    let jobs = tab.ci_view.as_ref()?.shown_jobs()?.as_ref().ok()?;
    Some(jobs.iter().map(|j| j.name.clone()).collect())
}

fn log(tab: &RepoTab) -> Option<Option<Result<String, String>>> {
    tab.ci_view.as_ref()?.log.clone()
}

#[test]
fn older_runs_answering_after_the_newer_ones_do_not_replace_them() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = shown(&ctx)?;
    recorded(|| tab.ci_act(CiAct::Reload, &ctx));
    let old = view(&tab)?.request;
    recorded(|| tab.ci_act(CiAct::Reload, &ctx));
    let new = view(&tab)?.request;
    assert!(new > old);
    // The older read answers first: the newer one is still awaited.
    let reads = deliver(
        &mut tab,
        Msg::CiRuns(old, Ok(builds(&[(3, "older")]))),
        &ctx,
    );
    assert!(reads.is_empty(), "an older read's runs started a jobs read");
    assert_eq!(run_names(&tab), ["one", "two"]);
    assert!(
        view(&tab)?.loading,
        "an older read ended the newer one's loading"
    );
    let reads = deliver(
        &mut tab,
        Msg::CiRuns(new, Ok(builds(&[(1, "newer")]))),
        &ctx,
    );
    assert_eq!(jobs_read(&tab, &reads)?, (new, 1));
    assert_eq!(run_names(&tab), ["newer"]);
    // And once the newer one is here, an older answer, run or failed, changes nothing.
    for older in [Ok(builds(&[(3, "older")])), Err("older failed".to_owned())] {
        assert!(deliver(&mut tab, Msg::CiRuns(old, older), &ctx).is_empty());
        assert_eq!(run_names(&tab), ["newer"]);
        assert_eq!(view(&tab)?.run, Some(1));
    }
    Ok(())
}

#[test]
fn runs_asked_for_before_another_run_was_picked_are_dropped() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = shown(&ctx)?;
    recorded(|| tab.ci_act(CiAct::Reload, &ctx));
    let reload = view(&tab)?.request;
    let reads = recorded(|| tab.ci_act(CiAct::SelectRun(project(), 2), &ctx));
    let (picked, run) = jobs_read(&tab, &reads)?;
    assert_eq!(run, 2);
    // The reload's runs would select run 1 again, or its first run: they are too old.
    let reads = deliver(
        &mut tab,
        Msg::CiRuns(reload, Ok(builds(&[(1, "one")]))),
        &ctx,
    );
    assert!(reads.is_empty());
    assert_eq!(
        view(&tab)?.run,
        Some(2),
        "an older read moved the selection"
    );
    assert_eq!(run_names(&tab), ["one", "two"]);
    deliver(
        &mut tab,
        Msg::CiJobs(picked, 2, Ok(vec![job(20, "test")])),
        &ctx,
    );
    assert_eq!(job_names(&tab), Some(vec!["test".to_owned()]));
    assert!(!view(&tab)?.loading);
    Ok(())
}

#[test]
fn jobs_of_a_run_no_longer_shown_are_dropped() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = shown(&ctx)?;
    let reads = recorded(|| tab.ci_act(CiAct::SelectRun(project(), 2), &ctx));
    let two = jobs_read(&tab, &reads)?;
    let reads = recorded(|| tab.ci_act(CiAct::SelectRun(project(), 1), &ctx));
    let one = jobs_read(&tab, &reads)?;
    assert_eq!((two.1, one.1), (2, 1));
    // Run 2's jobs answer first, while run 1's are awaited.
    deliver(
        &mut tab,
        Msg::CiJobs(two.0, 2, Ok(vec![job(20, "two")])),
        &ctx,
    );
    assert_eq!(job_names(&tab), None, "run 2's jobs were shown for run 1");
    assert!(view(&tab)?.jobs.is_none());
    assert!(
        view(&tab)?.loading,
        "an older read ended the newer one's loading"
    );
    deliver(
        &mut tab,
        Msg::CiJobs(one.0, 1, Ok(vec![job(10, "one")])),
        &ctx,
    );
    assert_eq!(job_names(&tab), Some(vec!["one".to_owned()]));
    assert_eq!(view(&tab)?.job, Some(10));
    // Answering after the newer read, they change nothing either, run or failed.
    for older in [Ok(vec![job(20, "two")]), Err("older failed".to_owned())] {
        deliver(&mut tab, Msg::CiJobs(two.0, 2, older), &ctx);
        assert_eq!(job_names(&tab), Some(vec!["one".to_owned()]));
        assert_eq!(view(&tab)?.job, Some(10));
    }
    Ok(())
}

#[test]
fn jobs_asked_for_before_a_reload_are_dropped_even_for_the_same_run() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = shown(&ctx)?;
    let reads = recorded(|| tab.ci_act(CiAct::SelectRun(project(), 2), &ctx));
    let (old, _) = jobs_read(&tab, &reads)?;
    recorded(|| tab.ci_act(CiAct::Reload, &ctx));
    let new = view(&tab)?.request;
    let reads = deliver(
        &mut tab,
        Msg::CiRuns(new, Ok(builds(&[(1, "one"), (2, "two")]))),
        &ctx,
    );
    assert_eq!(jobs_read(&tab, &reads)?, (new, 2));
    deliver(
        &mut tab,
        Msg::CiJobs(new, 2, Ok(vec![job(21, "newer")])),
        &ctx,
    );
    deliver(
        &mut tab,
        Msg::CiJobs(old, 2, Ok(vec![job(20, "older")])),
        &ctx,
    );
    assert_eq!(job_names(&tab), Some(vec!["newer".to_owned()]));
    assert_eq!(view(&tab)?.job, Some(21));
    Ok(())
}

#[test]
fn a_log_asked_for_before_the_run_changed_or_it_was_hidden_is_dropped() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = shown(&ctx)?;
    let reads = recorded(|| tab.ci_act(CiAct::ToggleLog, &ctx));
    assert_eq!(reads.len(), 1, "the failed jobs' log is read");
    let first = view(&tab)?.log_request;
    // Hidden and shown again: the first read is not the one awaited.
    recorded(|| tab.ci_act(CiAct::ToggleLog, &ctx));
    recorded(|| tab.ci_act(CiAct::ToggleLog, &ctx));
    let second = view(&tab)?.log_request;
    assert_ne!(first, second);
    deliver(&mut tab, Msg::CiLog(first, Ok("first".into())), &ctx);
    assert_eq!(log(&tab), Some(None), "an older log was shown");
    // Another run is picked, and its log asked for, before the second read answers.
    let reads = recorded(|| tab.ci_act(CiAct::SelectRun(project(), 2), &ctx));
    let (picked, _) = jobs_read(&tab, &reads)?;
    deliver(
        &mut tab,
        Msg::CiJobs(picked, 2, Ok(vec![job(20, "x")])),
        &ctx,
    );
    assert_eq!(log(&tab), None, "the log went with the run");
    deliver(&mut tab, Msg::CiLog(second, Ok("second".into())), &ctx);
    assert_eq!(log(&tab), None, "run 1's log came back for run 2");
    recorded(|| tab.ci_act(CiAct::ToggleLog, &ctx));
    let third = view(&tab)?.log_request;
    deliver(&mut tab, Msg::CiLog(third, Ok("third".into())), &ctx);
    for older in [first, second] {
        deliver(
            &mut tab,
            Msg::CiLog(older, Err("older failed".into())),
            &ctx,
        );
        assert_eq!(log(&tab), Some(Some(Ok("third".into()))));
    }
    Ok(())
}
