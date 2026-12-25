//! What the timeline undoes and redoes when a plan stopped partway, or was saved by an older
//! gitcraft (#193), on real repositories through the tab as the UI drives it.
use super::tab_tests::{act, commit, git_ok, open, repo, wait};
use super::*;
use crate::git;
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, OpKind, Refresh, RepoTab, Undo, UndoEntry};
use std::path::Path;

/// Every branch, and the one checked out.
fn branches(dir: &Path) -> String {
    let heads = git_ok(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads",
        ],
    );
    format!(
        "{}\n{heads}",
        git_ok(dir, &["rev-parse", "--symbolic-full-name", "HEAD"])
    )
}

fn current_label(tab: &RepoTab) -> String {
    let entry = tab.timeline.current_entry();
    entry.map(|e| e.label.clone()).unwrap_or_default()
}

/// Canceled at its third step: the entry it leaves covers the two that ran, and nothing the plan
/// would have done after them.
#[cfg(unix)]
#[test]
fn a_canceled_plan_is_undone_as_far_as_it_got() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};
    let dir = repo("cancel-midway");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    commit(&mut tab, &ctx, "a.txt", "Second");
    let (before, head) = (branches(&dir), git::head(&dir));
    // Not among the working tree's changes.
    let (ssh, started) = (dir.join(".git/hang.sh"), dir.join(".git/started"));
    std::fs::write(
        &ssh,
        format!("#!/bin/sh\n: > '{}'\nexec sleep 60\n", started.display()),
    )
    .map_err(|e| e.to_string())?;
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    git_ok(
        &dir,
        &["config", "core.sshCommand", &format!("'{}'", ssh.display())],
    );
    let ops = OperationPlan::default()
        .expect_checkout("refs/heads/main", &head)
        .git(&["branch", "made"])
        .git(&["reset", "-q", "--keep", "HEAD~1"])
        .git(&["fetch", "ssh://example.invalid/r.git"])
        .git(&["branch", "never"])
        .encode();
    let undo = Undo::Custom {
        undo: OperationPlan::default()
            .git(&["branch", "-D", "made", "never"])
            .encode(),
        redo: ops.clone(),
    };
    tab.run_ops(
        "Two branches",
        ops,
        Refresh::All,
        OpKind::Normal(undo, String::new()),
        &ctx,
    );
    let since = Instant::now();
    while !started.exists() && since.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    tab.apply(Action::CancelOp, &ctx);
    assert!(wait(&mut tab, &ctx, super::tab_tests::settled));
    let halfway = branches(&dir);
    assert!(
        halfway.contains("refs/heads/made") && !halfway.contains("never"),
        "{halfway}"
    );
    assert_eq!(current_label(&tab), "Two branches (stopped partway)");
    // Not the undo it was to have had finished: that one deletes a branch never made.
    assert!(
        tab.timeline
            .current_entry()
            .is_some_and(|e| e.undo.is_none())
    );
    act(&mut tab, &ctx, Action::Undo);
    let undone = branches(&dir);
    act(&mut tab, &ctx, Action::Redo);
    let redone = branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((undone, redone), (before, halfway));
    Ok(())
}

/// An undo that stops halfway leaves the entry it was undoing to be undone: once what stopped it
/// is out of the way, going back what it did, then undoing again, then redoing all work.
#[test]
fn an_undo_that_stopped_partway_can_be_finished_and_redone() -> Result<(), String> {
    let dir = repo("undo-midway");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    let before = branches(&dir);
    let base = git::head(&dir);
    let create = OperationPlan::default()
        .git(&["branch", "kept"])
        .git(&["checkout", "-q", "-b", "work"])
        .encode();
    let undo = Undo::Custom {
        undo: OperationPlan::default()
            .expect_symref("HEAD", "refs/heads/work")
            .expect_ref("refs/heads/work")
            .git(&["checkout", "-q", "main"])
            .git(&["branch", "-D", "work"])
            .git(&["branch", "-D", "kept"])
            .encode(),
        redo: OperationPlan::default()
            .expect_ref_at("refs/heads/main", &base)
            .encoded(create.clone())
            .encode(),
    };
    tab.run_ops(
        "Start work",
        create,
        Refresh::All,
        OpKind::Normal(undo, String::new()),
        &ctx,
    );
    assert!(wait(&mut tab, &ctx, super::tab_tests::settled));
    let made = branches(&dir);
    // Another Git is on that branch: deleting it fails.
    let lock = dir.join(".git/refs/heads/work.lock");
    std::fs::write(&lock, "").map_err(|e| e.to_string())?;
    act(&mut tab, &ctx, Action::Undo);
    let halfway = branches(&dir);
    let stopped = current_label(&tab);
    std::fs::remove_file(&lock).map_err(|e| e.to_string())?;
    act(&mut tab, &ctx, Action::Undo);
    let (back, label) = (branches(&dir), current_label(&tab));
    act(&mut tab, &ctx, Action::Undo);
    let undone = branches(&dir);
    // On to what it did, not to where it stopped the first time.
    act(&mut tab, &ctx, Action::Redo);
    let redone = branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(halfway.starts_with("refs/heads/main\n") && halfway.contains("refs/heads/work"));
    assert!(stopped.ends_with("(stopped partway)"), "{stopped}");
    assert_eq!((back, label.as_str()), (made.clone(), "Start work"));
    assert_eq!((undone, redone), (before, made));
    Ok(())
}

/// A redo that fails before it changed anything leaves the timeline where it was, so it can be asked for again.
#[test]
fn a_redo_that_failed_can_be_asked_for_again() -> Result<(), String> {
    let dir = repo("redo-refused");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    let made = commit(&mut tab, &ctx, "ä.txt", "Add ä");
    act(&mut tab, &ctx, Action::Undo);
    let undone = branches(&dir);
    let lock = dir.join(".git/HEAD.lock");
    std::fs::write(&lock, "").map_err(|e| e.to_string())?;
    act(&mut tab, &ctx, Action::Redo);
    let failed = (branches(&dir), tab.timeline.current);
    std::fs::remove_file(&lock).map_err(|e| e.to_string())?;
    act(&mut tab, &ctx, Action::Redo);
    let redone = git::head(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(failed, (undone, None));
    assert_eq!(redone, made);
    Ok(())
}

/// Tags before a push are made on their own, ahead of its preflight: not when a later step is a
/// push that preflight cannot see.
#[test]
fn a_plan_with_a_hidden_push_does_not_make_its_tags_first() -> Result<(), String> {
    let dir = repo("hidden-push");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    let mut ops = OperationPlan::default()
        .git(&["tag", "v1"])
        .git(&["push", "origin", "main"])
        .try_git(&["push", "origin", "other"], "optional")
        .encode();
    let entry: UndoEntry = serde_json::from_value(serde_json::json!({
        "label": "Edited", "undo": [], "redo": ops, "heads": null
    }))
    .map_err(|e| e.to_string())?;
    let mut redo = |ops: &[Vec<String>]| {
        tab.say_nothing();
        let kind = OpKind::Redo(entry.clone());
        tab.run_ops("Edited", ops.to_vec(), Refresh::All, kind, &ctx);
        let started = tab.busy_op.is_some();
        wait(&mut tab, &ctx, |t| t.busy_op.is_none());
        (started, tab.status.is_some(), git_ok(&dir, &["tag"]))
    };
    let refused = redo(&ops);
    ops.pop();
    let (started, _, tags) = redo(&ops);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(refused, (false, true, String::new()));
    assert_eq!((started, tags.as_str()), (true, "v1"));
    Ok(())
}

/// A version-1 timeline as the first builds wrote it, without the fields added since: its undo
/// and redo run, and what is saved after is still version 1 and says the same steps.
#[test]
fn an_undo_saved_by_an_older_build_is_undone_and_redone() -> Result<(), String> {
    let dir = repo("old-file");
    let ctx = egui::Context::default();
    let base = git::head(&dir);
    std::fs::write(dir.join("f"), "f").map_err(|e| e.to_string())?;
    git_ok(&dir, &["add", "f"]);
    git_ok(&dir, &["commit", "-q", "-m", "Made then"]);
    let made = git::head(&dir);
    let old = include_str!("../operation_plan/fixtures/v1/timeline_legacy_fields.json");
    let old = old
        .replace(&"a0".repeat(20), &base)
        .replace(&"a1".repeat(20), &made);
    let mut old: serde_json::Value = serde_json::from_str(&old).map_err(|e| e.to_string())?;
    // The commit alone: the others are about branches this repository doesn't have.
    let entries = old["entries"].as_array_mut().ok_or("entries")?;
    entries.truncate(1);
    old["current"] = 1.into();
    let steps = old["entries"][0]["undo"].clone();
    let file = store::file(&dir).ok_or("no data folder")?;
    std::fs::create_dir_all(file.parent().ok_or("folder")?).map_err(|e| e.to_string())?;
    std::fs::write(&file, old.to_string()).map_err(|e| e.to_string())?;
    let mut tab = open(&dir, &ctx);
    let label = current_label(&tab);
    act(&mut tab, &ctx, Action::Undo);
    let undone = (git::head(&dir), git_ok(&dir, &["status", "--porcelain"]));
    act(&mut tab, &ctx, Action::Redo);
    let redone = git::head(&dir);
    let written = wait(&mut tab, &ctx, |t| {
        store::load(&t.path).is_ok_and(|s| s.folder == t.path.display().to_string())
    });
    let saved = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(label, "Commit");
    // `reset --soft`, as it was saved: the change is staged.
    assert_eq!(undone, (base, "A  f".to_owned()));
    assert_eq!(redone, made);
    assert!(written);
    let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
    assert_eq!(saved["version"], 1);
    for steps_of in ["undo", "redo", "heads"] {
        assert_eq!(
            saved["entries"][0]["undo"][steps_of], steps[steps_of],
            "{steps_of}"
        );
    }
    Ok(())
}

/// A file from a newer gitcraft may hold steps this one can't read: it is left as it is, whatever
/// is done meanwhile.
#[test]
fn a_file_from_a_newer_build_is_never_written_over() -> Result<(), String> {
    let dir = repo("newer-file");
    let ctx = egui::Context::default();
    let file = store::file(&dir).ok_or("no data folder")?;
    let newer = r#"{"version":2,"entries":[],"current":null,"seen":null,"next_id":0,"plans":[]}"#;
    std::fs::create_dir_all(file.parent().ok_or("folder")?).map_err(|e| e.to_string())?;
    std::fs::write(&file, newer).map_err(|e| e.to_string())?;
    let mut tab = open(&dir, &ctx);
    let base = git::head(&dir);
    let made = commit(&mut tab, &ctx, "a.txt", "Meanwhile");
    // Undone all the same, from memory.
    act(&mut tab, &ctx, Action::Undo);
    let undone = git::head(&dir);
    let kept = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(made, base);
    assert_eq!(undone, base);
    assert_eq!(kept, newer);
    assert!(tab.timeline.read_only);
    Ok(())
}
