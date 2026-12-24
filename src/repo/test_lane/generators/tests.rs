//! Checking generated files through the tab, as the window drives it: refused, allowed, a
//! stale output staged and taken back.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};

use super::stage::{chosen, stage_steps};
use super::*;
use crate::git::fixture::Repo;
use crate::git::{GENERATORS_FILE, GeneratedFile, GeneratorOutcome, GeneratorReport};
use crate::repo::hang_diagnostics as diag;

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

fn changes(files: &[(char, &str)]) -> Vec<GeneratedFile> {
    (files.iter())
        .map(|(change, path)| GeneratedFile {
            path: (*path).to_owned(),
            change: *change,
        })
        .collect()
}

fn run_steps(repo: &Repo, steps: Vec<Vec<String>>) -> Result<(), String> {
    for step in steps {
        let step: Vec<&str> = step.iter().map(String::as_str).collect();
        repo.git(&step)?;
    }
    Ok(())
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

#[test]
fn the_steps_stage_exactly_the_paths_and_refuse_ones_staged_since() -> Result<(), String> {
    let repo = Repo::new("generators-steps")?;
    repo.commit(
        "base",
        &[("[x]", Some("1")), ("gone", Some("1")), ("x", Some("1"))],
    )?;
    let from = repo.git(&["write-tree"])?.trim().to_owned();
    repo.git(&["rm", "-q", "--cached", "gone"])?;
    for (path, text) in [("[x]", "2"), ("new", "2"), ("x", "2")] {
        std::fs::write(repo.path().join(path), text).map_err(|e| e.to_string())?;
    }
    repo.git(&["add", "-A"])?;
    repo.git(&["rm", "-q", "--cached", "--ignore-unmatch", "gone"])?;
    let to = repo.git(&["write-tree"])?.trim().to_owned();
    repo.git(&["read-tree", &from])?;
    let files = changes(&[('M', "[x]"), ('D', "gone"), ('A', "new")]);
    // Announced, but not staged: nothing would be lost.
    repo.git(&["add", "-N", "new"])?;
    run_steps(&repo, stage_steps(&from, &to, &files, 'D'))?;
    // `[x]` is a name here, not a pattern: `x` stays.
    assert_eq!(staged(&repo, "x")?, "1");
    assert_eq!(staged(&repo, "[x]")?, "2");
    assert_eq!(staged(&repo, "new")?, "2");
    assert!(staged(&repo, "gone").is_err());
    run_steps(&repo, stage_steps(&to, &from, &files, 'A'))?;
    assert_eq!(repo.git(&["write-tree"])?.trim(), from);
    repo.git(&["update-index", "--add", "new"])?;
    assert!(run_steps(&repo, stage_steps(&from, &to, &files, 'D')).is_err());
    assert_eq!(staged(&repo, "[x]")?, "1");
    Ok(())
}

/// An index can't hold both `out/a` and `out/a/b`, so neither way may drop one unasked.
#[test]
fn a_file_that_became_a_folder_is_staged_and_taken_back_whole() -> Result<(), String> {
    let repo = Repo::new("generators-folder")?;
    repo.commit("base", &[("out/a", Some("1")), ("other", Some("1"))])?;
    let from = repo.git(&["write-tree"])?.trim().to_owned();
    std::fs::remove_file(repo.path().join("out/a")).map_err(|e| e.to_string())?;
    std::fs::create_dir(repo.path().join("out/a")).map_err(|e| e.to_string())?;
    std::fs::write(repo.path().join("out/a/b"), "2").map_err(|e| e.to_string())?;
    repo.git(&["add", "-A"])?;
    let to = repo.git(&["write-tree"])?.trim().to_owned();
    let both = changes(&[('D', "out/a"), ('A', "out/a/b")]);
    let back = changes(&[('A', "out/a"), ('D', "out/a/b")]);
    for (files, before, after) in [(both, &from, &to), (back, &to, &from)] {
        repo.git(&["read-tree", before])?;
        let report = GeneratorReport {
            name: "g".into(),
            outcome: GeneratorOutcome::Stale,
            lines: Vec::new(),
            elapsed: Duration::ZERO,
            files: files.clone(),
        };
        let new = files.iter().find(|file| file.change == 'A');
        let picked = new.map(|file| file.path.clone()).into_iter().collect();
        let files = chosen(&[report], &picked);
        assert_eq!(files.len(), 2);
        run_steps(&repo, stage_steps(before, after, &files, 'D'))?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), after);
        run_steps(&repo, stage_steps(after, before, &files, 'A'))?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), before);
    }
    Ok(())
}

#[test]
fn many_paths_are_split_over_commands() {
    let paths: Vec<String> = (0..2000)
        .map(|n| format!("generated/file-{n:05}"))
        .collect();
    let files: Vec<(char, &str)> = paths.iter().map(|path| ('M', path.as_str())).collect();
    let steps = stage_steps("a", "b", &changes(&files), 'D');
    let restored: usize = (steps.iter())
        .filter(|s| s[1] == "restore")
        .map(|s| s.len() - 5)
        .sum();
    assert_eq!(restored, paths.len());
    assert!(steps.len() > 2);
    for step in &steps {
        assert!(step.iter().map(|a| a.len() + 3).sum::<usize>() < 20 * 1024);
    }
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
