//! Checking generated files through the tab, as the window drives it: refused, allowed, a
//! stale output staged and taken back.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::stage::{stage_steps, step};
use super::*;
use crate::git::fixture::Repo;
use crate::git::{GENERATORS_FILE, GeneratedFile};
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

/// Two trees of one repository, the index at the first, with `files` as the first has them.
fn trees(
    repo: &Repo,
    from: &[(&str, &str)],
    to: &[(&str, &str)],
) -> Result<(String, String), String> {
    let mut made = Vec::new();
    for files in [to, from] {
        repo.git(&["read-tree", "--empty"])?;
        for (path, text) in files {
            std::fs::write(repo.path().join("blob"), text).map_err(|e| e.to_string())?;
            let blob = repo.git(&["hash-object", "-w", "blob"])?;
            let entry = format!("100644,{},{path}", blob.trim());
            repo.git(&["update-index", "--add", "--cacheinfo", &entry])?;
        }
        made.push(repo.git(&["write-tree"])?.trim().to_owned());
    }
    let from = made.pop().ok_or("no tree")?;
    Ok((from, made.pop().ok_or("no tree")?))
}

/// The tree that staging `files` of the tree `to` makes, and the steps to it.
fn picked(
    repo: &Repo,
    (from, to): (&str, &str),
    files: &[(char, &str)],
) -> Result<(String, Vec<Vec<String>>), String> {
    let fingerprint = git::staged_fingerprint(repo.path(), "allowed")?;
    let key = git::StagedKey {
        tree: from.to_owned(),
        fingerprint,
    };
    let files = changes(files);
    let made = git::tree_with_generated(repo.path(), "allowed", (&key, to), &files)?;
    let made = made.ok_or("the index is another one")?;
    let steps = stage_steps(from, &made.tree, &made.announced);
    Ok((made.tree, steps))
}

#[test]
fn staging_takes_exactly_the_files_picked_and_nothing_when_one_was_staged_since()
-> Result<(), String> {
    let repo = Repo::new("generators-steps")?;
    let (from, to) = trees(
        &repo,
        &[("[x]", "1"), ("gone", "1"), ("rest", "1"), ("x", "1")],
        &[("[x]", "2"), ("new", "2"), ("rest", "2"), ("x", "2")],
    )?;
    // Announced, but not staged: nothing would be lost.
    std::fs::write(repo.path().join("new"), "mine").map_err(|e| e.to_string())?;
    repo.git(&["add", "-N", "new"])?;
    let files = [('M', "[x]"), ('D', "gone"), ('A', "new")];
    let (tree, steps) = picked(&repo, (&from, &to), &files)?;
    // Staged meanwhile, but none of what was picked: it stays.
    let blob = repo.git(&["hash-object", "-w", "new"])?;
    let mine = |path: &str| format!("100644,{},{path}", blob.trim());
    repo.git(&["update-index", "--add", "--cacheinfo", &mine("other")])?;
    run_steps(&repo, steps)?;
    // `[x]` is a name here, not a pattern: `x` stays.
    for (path, text) in [("x", "1"), ("rest", "1"), ("[x]", "2"), ("new", "2")] {
        assert_eq!(staged(&repo, path)?, text, "{path}");
    }
    assert!(staged(&repo, "gone").is_err());
    run_steps(&repo, step(&tree, &from).encode())?;
    assert!(staged(&repo, "new").is_err());
    assert_eq!(staged(&repo, "gone")?, "1");
    assert_eq!(staged(&repo, "other")?, "mine");
    // One of them staged by hand since: none is taken.
    repo.git(&["update-index", "--add", "--cacheinfo", &mine("new")])?;
    assert!(run_steps(&repo, step(&from, &tree).encode()).is_err());
    assert_eq!(staged(&repo, "[x]")?, "1");
    assert_eq!(staged(&repo, "new")?, "mine");
    Ok(())
}

/// An index can't hold both `out/a` and `out/a/b`: picking one takes the place of the other.
#[test]
fn a_file_that_became_a_folder_is_staged_and_taken_back_whole() -> Result<(), String> {
    let repo = Repo::new("generators-folder")?;
    let file = [("other", "1"), ("out/a", "1")];
    let folder = [("other", "1"), ("out/a/b", "2")];
    for (from, to, new) in [(&file, &folder, "out/a/b"), (&folder, &file, "out/a")] {
        let (from, to) = trees(&repo, from, to)?;
        let (tree, steps) = picked(&repo, (&from, &to), &[('A', new)])?;
        assert_eq!(tree, to);
        run_steps(&repo, steps)?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), to);
        run_steps(&repo, step(&to, &from).encode())?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), from);
    }
    Ok(())
}

/// More paths than one command line holds.
#[test]
fn thousands_of_files_are_staged_at_once() -> Result<(), String> {
    let repo = Repo::new("generators-many")?;
    let folder = "a-folder-of-generated-files".repeat(3);
    let paths: Vec<String> = (0..600).map(|n| format!("{folder}/{n:05}")).collect();
    std::fs::create_dir(repo.path().join(&folder)).map_err(|e| e.to_string())?;
    repo.git(&["read-tree", "--empty"])?;
    let from = repo.git(&["write-tree"])?.trim().to_owned();
    for path in &paths {
        std::fs::write(repo.path().join(path), path).map_err(|e| e.to_string())?;
    }
    repo.git(&["add", "-A"])?;
    let to = repo.git(&["write-tree"])?.trim().to_owned();
    repo.git(&["read-tree", &from])?;
    repo.git(&["add", "-N", "."])?;
    let files: Vec<(char, &str)> = paths.iter().map(|path| ('A', path.as_str())).collect();
    let (tree, steps) = picked(&repo, (&from, &to), &files)?;
    assert_eq!(tree, to);
    assert!(steps.len() > 3);
    for step in &steps {
        assert!(step.iter().map(|a| a.len() + 3).sum::<usize>() < 20 * 1024);
    }
    run_steps(&repo, steps)?;
    assert_eq!(repo.git(&["write-tree"])?.trim(), to);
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
    Settings::default().put_for_test(&ctx);
    tab.stop_forbidden_run(&ctx);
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
