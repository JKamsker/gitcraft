//! Checking generated files through the tab, as the window drives it: refused, allowed, a
//! stale output staged and taken back.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::*;
use crate::git::GENERATORS_FILE;
use crate::git::fixture::Repo;
use crate::repo::hang_diagnostics as diag;

mod staging;

const COPY: &str = r#"{"generators":[{"name":"client","command":"cp schema client.txt","outputs":["client.txt"]}]}"#;

fn stale_repo(name: &str) -> Result<diag::Owned<Repo>, String> {
    let repo = diag::owned("remove repository", Repo::new(name)?);
    repo.commit(
        "base",
        &[
            ("schema", Some("v1\n")),
            ("client.txt", Some("v1\n")),
            ("other", Some("1\n")),
        ],
    )?;
    let folder = repo.path().join(".gitcraft");
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    std::fs::write(repo.path().join(GENERATORS_FILE), COPY).map_err(|e| e.to_string())?;
    std::fs::write(repo.path().join("schema"), "v2\n").map_err(|e| e.to_string())?;
    repo.git(&["add", "-A"])?;
    Ok(repo)
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    Settings::default().put_for_test(&ctx);
    ctx
}

fn settle(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    done: impl Fn(&RepoTab) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        diag::poll(tab, ctx);
        tab.verify_generators(ctx);
        let state = &tab.test_lane.generators;
        let quiet = !state.reading && !state.verifying && !state.busy() && !state.outdated;
        if quiet && tab.settled() && done(tab) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Err("the tab never settled".into())
}

fn open(repo: &Repo, ctx: &egui::Context) -> Result<diag::Owned<RepoTab>, String> {
    let mut tab = diag::live_tab(RepoTab::new(repo.path().to_path_buf(), ctx));
    act(&mut tab, GeneratorAct::Open, ctx)?;
    Ok(tab)
}

fn act(tab: &mut RepoTab, act: GeneratorAct, ctx: &egui::Context) -> Result<(), String> {
    tab.apply(action(act), ctx);
    settle(tab, ctx, |t| t.test_lane.generators.definitions.is_some())
}

fn staged(repo: &Repo, path: &str) -> Result<String, String> {
    repo.git(&["show", &format!(":{path}")])
}

#[test]
fn a_stale_output_is_staged_once_allowed_and_taken_back_by_undo() -> Result<(), String> {
    let repo = stale_repo("generators-flow")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    // Not allowed: asking to run, or allowing something else than what is shown, runs nothing.
    act(&mut tab, GeneratorAct::Run, &ctx)?;
    act(&mut tab, GeneratorAct::Allow("other".into()), &ctx)?;
    assert!(tab.test_lane.generators.result.is_none());
    assert!(Settings::get(&ctx).allowed_generators.is_empty());

    let digest = (tab.test_lane.generators.shown().ok_or("no definitions")?)
        .digest
        .clone();
    act(&mut tab, GeneratorAct::Allow(digest), &ctx)?;
    let state = &tab.test_lane.generators;
    assert!(matches!(&state.result, Some(Ok(_))) && !state.stale);
    assert_eq!(state.picked, BTreeSet::from(["client.txt".to_owned()]));
    assert_eq!(staged(&repo, "client.txt")?, "v1\n");

    act(&mut tab, GeneratorAct::Stage, &ctx)?;
    assert_eq!(staged(&repo, "client.txt")?, "v2\n");
    let file = std::fs::read_to_string(repo.path().join("client.txt")).unwrap_or_default();
    assert_eq!(file, "v1\n", "the working file stays as it was");
    assert!(tab.test_lane.generators.stale);

    tab.apply(Action::Undo, &ctx);
    settle(&mut tab, &ctx, |_| {
        staged(&repo, "client.txt").is_ok_and(|text| text == "v1\n")
    })?;

    let mut acts = Vec::new();
    assert!(tab.escape_generators(&mut acts));
    assert!(matches!(
        acts[..],
        [Action::TestLane(LaneAct::Generators(GeneratorAct::Close))]
    ));
    // Taken back, the consent no longer lets them run.
    act(&mut tab, GeneratorAct::Withdraw, &ctx)?;
    let runs = tab.test_lane.generators.runs;
    act(&mut tab, GeneratorAct::Run, &ctx)?;
    assert_eq!(tab.test_lane.generators.runs, runs);
    Ok(())
}

#[test]
fn a_result_of_an_older_index_is_not_staged() -> Result<(), String> {
    let repo = stale_repo("generators-older")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    let digest = tab.test_lane.generators.shown().map(|d| d.digest.clone());
    act(
        &mut tab,
        GeneratorAct::Allow(digest.unwrap_or_default()),
        &ctx,
    )?;
    std::fs::write(repo.path().join("client.txt"), "by hand\n").map_err(|e| e.to_string())?;
    repo.git(&["add", "client.txt"])?;
    // Before the tab has noticed.
    tab.test_lane.generators.stale = false;
    act(&mut tab, GeneratorAct::Stage, &ctx)?;
    assert!(tab.test_lane.generators.stale);
    assert_eq!(staged(&repo, "client.txt")?, "by hand\n");
    Ok(())
}

/// A run goes on when the definitions staged meanwhile aren't allowed, so it can be stopped then.
#[test]
fn a_run_can_be_stopped_whatever_the_window_shows() -> Result<(), String> {
    let repo = stale_repo("generators-stop")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    let stop = RunStop::default();
    tab.test_lane.generators.stop = Some(stop.clone());
    assert!(tab.allowed_generators(&ctx).is_none());
    let mut harness = Harness::new_ui_state(
        |ui, (tab, acts): &mut (&mut RepoTab, Vec<Action>)| {
            Settings::default().put_for_test(ui.ctx());
            tab.generators_window(ui.ctx(), acts);
        },
        (&mut *tab, Vec::new()),
    );
    for _ in 0..3 {
        harness.step();
    }
    harness
        .get_by_label(crate::i18n::text("generators-stop"))
        .click();
    harness.step();
    harness.step();
    assert!(matches!(
        harness.state().1[..],
        [Action::TestLane(LaneAct::Generators(GeneratorAct::Stop))]
    ));
    drop(harness);
    tab.apply(action(GeneratorAct::Withdraw), &ctx);
    assert!(stop.stopped(), "taking the consent back stops the run");
    Ok(())
}

#[test]
fn a_consent_forgotten_in_the_settings_stops_the_run() -> Result<(), String> {
    let repo = stale_repo("generators-forget")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    let key = tab.generator_repo();
    let stop = RunStop::default();
    tab.test_lane.generators.stop = Some(stop.clone());
    tab.test_lane.generators.running = "digest".into();
    let mut settings = Settings::get(&ctx);
    git::allow_generators(&mut settings.allowed_generators, &key, Some("digest"));
    settings.put_for_test(&ctx);
    tab.stop_forbidden_run(&ctx);
    assert!(!stop.stopped());
    // As in the settings, with another tab shown.
    tab.test_lane.generators.open = false;
    Settings::default().put_for_test(&ctx);
    tab.poll_parked_view(&ctx);
    assert!(stop.stopped());
    Ok(())
}

/// Whoever writes the definitions chooses how many files they cover, and their names.
#[test]
fn a_consent_to_very_many_files_lists_only_some() -> Result<(), String> {
    let repo = stale_repo("generators-hostile")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    let state = &mut tab.test_lane.generators;
    let Some(Ok(Some(definitions))) = &mut state.definitions else {
        return Err("no definitions".into());
    };
    definitions.covered = (0..100_000).map(|n| format!("tools/{n}")).collect();
    definitions.covered[1] = format!("a\nb\u{202e}{}", "c".repeat(100_000));
    let mut harness = Harness::new_ui_state(
        |ui, tab: &mut &mut RepoTab| {
            Settings::default().put_for_test(ui.ctx());
            tab.generators_window(ui.ctx(), &mut Vec::new());
        },
        &mut *tab,
    );
    for _ in 0..3 {
        harness.step();
    }
    let more = crate::i18n::message("generators-more", &[("count", 99_980.into())]);
    harness.get_by_label(&more);
    let list = harness.get_by_label_contains("tools/19");
    let list = list.accesskit_node().value().unwrap_or_default();
    assert_eq!(list.lines().count(), 20);
    assert!(list.contains("a\\nb\\u{202e}cc") && list.len() < 2000);
    Ok(())
}

#[test]
fn the_window_shows_the_whole_command_before_it_can_be_allowed() -> Result<(), String> {
    let repo = stale_repo("generators-window")?;
    let ctx = context();
    let mut tab = open(&repo, &ctx)?;
    let mut harness = Harness::new_ui_state(
        |ui, (tab, acts): &mut (&mut RepoTab, Vec<Action>)| {
            Settings::default().put_for_test(ui.ctx());
            tab.generators_window(ui.ctx(), acts);
        },
        (&mut *tab, Vec::new()),
    );
    for _ in 0..3 {
        harness.step();
    }
    harness.get_by_label("cp schema client.txt");
    assert!(
        harness
            .query_by_label(crate::i18n::text("generators-run"))
            .is_none()
    );
    harness
        .get_by_label(crate::i18n::text("generators-refuse"))
        .click();
    harness.step();
    harness.step();
    let acts = &harness.state().1;
    assert!(matches!(
        acts[..],
        [Action::TestLane(LaneAct::Generators(GeneratorAct::Close))]
    ));
    harness
        .get_by_label(crate::i18n::text("generators-allow"))
        .click();
    harness.step();
    harness.step();
    assert!(matches!(
        harness.state().1.last(),
        Some(Action::TestLane(LaneAct::Generators(GeneratorAct::Allow(
            _
        ))))
    ));
    Ok(())
}
