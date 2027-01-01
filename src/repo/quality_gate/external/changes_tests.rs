//! Analyzers of uncommitted changes: what they are asked about is exactly what the diff
//! compares, nothing of the repository but its objects changes for it, and what they found is
//! shown for those changes only.

use super::view_tests::{click, counted, elsewhere, error_mark, harness_of, shows, t, trust};
use super::*;
use crate::analysis::external::{HeadKind, Revisions};
use crate::git::fixture::Repo;
use crate::git::{StatusFile, lost_commits};
use egui_kittest::kittest::Queryable;

fn write(repo: &Repo, path: &str, text: &str) -> Result<(), String> {
    std::fs::write(repo.path().join(path), text).map_err(|e| e.to_string())
}

fn work(path: &str, area: Area) -> DiffKey {
    DiffKey::Work(StatusFile {
        path: path.into(),
        old_path: None,
        code: 'M',
        area,
    })
}

/// What `git diff` says between the commits of `revisions`.
fn diff(repo: &Repo, revisions: &Revisions) -> Result<String, String> {
    let base = revisions.base.as_deref().ok_or("no base")?;
    repo.git(&["diff", base, &revisions.head])
}

#[test]
fn each_comparison_is_of_the_two_sides_its_diff_shows() -> Result<(), String> {
    let repo = Repo::new("changes-sides")?;
    let one = repo.commit("one", &[("a b", Some("1\n")), ("gone", Some("x\n"))])?;
    let two = repo.commit("two", &[("a b", Some("1\n2\n"))])?;
    // Nothing staged: the base is the commit itself.
    write(&repo, "a b", "1\n2\n3\n")?;
    let unstaged = changes::resolve(repo.path(), &Comparison::Unstaged)?;
    assert_eq!(unstaged.base.as_deref(), Some(two.as_str()));
    assert_eq!(unstaged.kind, HeadKind::WorkingTree);
    assert_eq!(diff(&repo, &unstaged)?, repo.git(&["diff"])?);

    // Something staged, something more, a deleted file and a new one.
    repo.git(&["add", "a b"])?;
    write(&repo, "a b", "0\n1\n2\n3\n")?;
    std::fs::remove_file(repo.path().join("gone")).map_err(|e| e.to_string())?;
    let status = |repo: &Repo| repo.git(&["status", "--porcelain=v2", "--branch"]);
    let (refs, before) = (repo.git(&["for-each-ref"])?, status(&repo)?);
    let staged = changes::resolve(repo.path(), &Comparison::Staged)?;
    assert_eq!(staged.base.as_deref(), Some(two.as_str()));
    assert_eq!(staged.kind, HeadKind::Staged);
    assert_eq!(diff(&repo, &staged)?, repo.git(&["diff", "--cached"])?);
    let unstaged = changes::resolve(repo.path(), &Comparison::Unstaged)?;
    assert_eq!(unstaged.base, Some(staged.head.clone()));
    assert_eq!(diff(&repo, &unstaged)?, repo.git(&["diff"])?);
    let since = changes::resolve(repo.path(), &Comparison::Since(one.clone()))?;
    assert_eq!(since.base.as_ref(), Some(&one));
    assert_eq!(diff(&repo, &since)?, repo.git(&["diff", &one])?);
    // The same changes are the same commits; a new file is one more.
    assert_eq!(
        unstaged,
        changes::resolve(repo.path(), &Comparison::Unstaged)?
    );
    write(&repo, "new", "n\n")?;
    let with_new = changes::resolve(repo.path(), &Comparison::Unstaged)?;
    assert_ne!(unstaged, with_new);
    assert_eq!(
        repo.git(&["show", &format!("{}:new", with_new.head)])?,
        "n\n"
    );
    std::fs::remove_file(repo.path().join("new")).map_err(|e| e.to_string())?;

    // The index, the files and the refs are as they were, and nothing looks lost.
    assert_eq!(status(&repo)?, before);
    assert_eq!(repo.git(&["for-each-ref"])?, refs);
    assert!(lost_commits(repo.path(), &Default::default())?.is_empty());
    let left = std::fs::read_dir(repo.path().join(".git")).map_err(|e| e.to_string())?;
    let left = left.filter_map(Result::ok).map(|e| e.file_name());
    assert!(
        !left
            .into_iter()
            .any(|n| n.to_string_lossy().starts_with("gitcraft-"))
    );

    Ok(())
}

#[test]
fn before_the_first_commit_everything_is_new() -> Result<(), String> {
    let repo = Repo::new("changes-unborn")?;
    write(&repo, "a", "1\n")?;
    let unstaged = changes::resolve(repo.path(), &Comparison::Unstaged)?;
    assert_eq!(unstaged.base, None);
    assert_eq!(repo.git(&["show", &format!("{}:a", unstaged.head)])?, "1\n");
    repo.git(&["add", "a"])?;
    write(&repo, "a", "2\n")?;
    let staged = changes::resolve(repo.path(), &Comparison::Staged)?;
    assert_eq!(staged.base, None);
    let unstaged = changes::resolve(repo.path(), &Comparison::Unstaged)?;
    assert_eq!(unstaged.base, Some(staged.head));
    assert_eq!(diff(&repo, &unstaged)?, repo.git(&["diff"])?);
    Ok(())
}

#[test]
fn an_index_with_conflicts_is_refused_with_the_reason() -> Result<(), String> {
    let repo = Repo::new("changes-conflict")?;
    let one = repo.commit("one", &[("a", Some("1\n"))])?;
    let two = repo.commit("two", &[("a", Some("2\n"))])?;
    repo.git(&["checkout", "-q", "--detach", &one])?;
    repo.commit("three", &[("a", Some("3\n"))])?;
    assert!(repo.git(&["merge", "-q", &two]).is_err());
    let why = crate::i18n::text("backend-index-has-conflicts").to_owned();
    for of in [Comparison::Staged, Comparison::Unstaged] {
        assert_eq!(changes::resolve(repo.path(), &of), Err(why.clone()));
    }
    // The files as they are can be compared with a commit all the same.
    let since = changes::resolve(repo.path(), &Comparison::Since(one))?;
    assert!(diff(&repo, &since)?.contains("<<<<<<<"));
    assert_eq!(comparison(&work("a", Area::Conflicted)), None);
    Ok(())
}

/// Reads the diff open again, as when the working tree changed.
fn read_again(h: &mut egui_kittest::Harness<'_, super::view_tests::Shown>) {
    let ctx = h.ctx.clone();
    h.state_mut().settle(&ctx, |tab| {
        // Its status still lists the file.
        if let Some(DiffKey::Work(file)) = tab.diff.as_ref().map(|view| view.key.clone()) {
            tab.work.unstaged = vec![file];
        }
        tab.refresh_work_diff(&ctx);
    });
    h.run_steps(4);
}

fn said(id: &'static str, kind: &'static str) -> String {
    let args = [
        ("kind", kind.into()),
        ("revisions", "".into()),
        ("marked", 1usize.into()),
    ];
    crate::i18n::message(id, &args)
}

#[test]
fn what_was_found_is_shown_for_those_changes_only() -> Result<(), String> {
    let edited = "fn a() {\n    2\n}\n";
    let (repo, mut h) = harness_of("changes-view", |repo, _| {
        write(repo, "src/lib.rs", edited)?;
        Ok(work("src/lib.rs", Area::Unstaged))
    })?;
    let ran = repo.path().join(".git/fake-ran");
    let objects = || repo.git(&["count-objects"]);
    let before = objects()?;
    trust(&mut h);
    assert!(shows(&h, &said("diff-annotations-not-run", "unstaged")));
    assert!(!ran.exists(), "trusting runs nothing");
    assert_eq!(
        objects()?,
        before,
        "nothing is written until it is asked for"
    );

    click(&mut h, t("diff-annotations-run"));
    h.run_steps(4);
    assert!(ran.exists());
    assert!(shows(&h, &said("diff-annotations-current", "unstaged")));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);

    // Its line can be picked to be staged, and still says what was found.
    h.get_by_label(&error_mark()).hover();
    h.run_steps(8);
    assert!(h.query_by_label_contains("a bare number").is_some());
    // What has no line here opens the file as it is on disk.
    click(&mut h, &counted("diff-annotations-listed", 1));
    click(&mut h, &elsewhere());
    let opened = h.state().opened.last().cloned();
    assert_eq!(opened, Some(("src/other.rs".into(), None, 7)));

    // Other changes: nothing is said of them, and the old isn't shown.
    write(&repo, "src/lib.rs", "fn a() {\n    2\n    3\n}\n")?;
    read_again(&mut h);
    assert!(shows(&h, &said("diff-annotations-stale", "unstaged")));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    assert!(!shows(&h, t("diff-annotations-summaries")));
    // That is known now: nothing more is written of them, until they are analyzed again.
    let before = objects()?;
    write(&repo, "src/lib.rs", "fn a() {\n    2\n    4\n}\n")?;
    read_again(&mut h);
    assert!(shows(&h, &said("diff-annotations-stale", "unstaged")));
    assert_eq!(objects()?, before);
    click(&mut h, t("diff-annotations-run-again"));
    h.run_steps(4);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    assert_eq!(h.state().tab.quality_gate.external.runs.len(), 1);
    // The same changes, read again: still shown. Another file changed: not any more.
    read_again(&mut h);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    write(&repo, "other", "x\n")?;
    read_again(&mut h);
    assert!(shows(&h, &said("diff-annotations-stale", "unstaged")));

    // No longer trusted: forgotten, and nothing more is written of the changes.
    click(&mut h, t("diff-annotations-distrust"));
    assert!(h.state().tab.quality_gate.external.runs.is_empty());
    let before = objects()?;
    write(&repo, "src/lib.rs", "fn b() {}\n")?;
    read_again(&mut h);
    assert!(!shows(&h, t("diff-annotations-run-again")));
    assert_eq!(objects()?, before);
    Ok(())
}

#[test]
fn a_run_on_changes_can_be_cancelled_before_they_are_taken() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-cancelled", |repo, _| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        repo.git(&["add", "-A"])?;
        Ok(work("src/lib.rs", Area::Staged))
    })?;
    trust(&mut h);
    h.state_mut().hold = true;
    click(&mut h, t("diff-annotations-run"));
    assert_eq!(h.state().held.len(), 1);
    assert!(!shows(&h, t("diff-annotations-run")), "not twice at once");
    click(&mut h, t("diff-annotations-cancel"));
    let cancelled = format!("fake: {}", Failure::Cancelled.text());
    assert!(shows(&h, &cancelled));
    let ctx = h.ctx.clone();
    let state = h.state_mut();
    state.hold = false;
    for job in std::mem::take(&mut state.held) {
        let answer = job();
        state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    }
    h.run_steps(4);
    assert!(shows(&h, &cancelled));
    assert!(!repo.path().join(".git/fake-ran").exists());
    // And run after all.
    click(&mut h, t("diff-annotations-run-again"));
    h.run_steps(4);
    assert!(shows(&h, &said("diff-annotations-current", "staged")));
    Ok(())
}

#[test]
fn changes_made_while_the_analyzers_run_are_not_called_analyzed() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-meanwhile", |repo, _| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        Ok(work("src/lib.rs", Area::Unstaged))
    })?;
    trust(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().hold = true;
    click(&mut h, t("diff-annotations-run"));
    // The changes are taken, then there are others, then the analyzers end.
    let state = h.state_mut();
    let answer = state.held.remove(0)();
    state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    write(&repo, "src/lib.rs", "fn a() {\n    22\n    1\n}\n")?;
    state.hold = false;
    for job in std::mem::take(&mut state.held) {
        let answer = job();
        state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    }
    h.run_steps(6);
    assert!(repo.path().join(".git/fake-ran").exists());
    assert!(shows(&h, &said("diff-annotations-stale", "unstaged")));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    Ok(())
}

#[test]
fn analyzers_can_be_cancelled_while_their_changes_are_looked_at() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-looking", |repo, _| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        Ok(work("src/lib.rs", Area::Unstaged))
    })?;
    trust(&mut h);
    click(&mut h, t("diff-annotations-run"));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    // The same changes, read again, and the look at them takes its time.
    if let Some(run) = h.state_mut().tab.quality_gate.external.runs.back_mut() {
        run.analyzers[1].1 = Progress::Running;
    }
    h.state_mut().hold = true;
    if let Some(view) = h.state_mut().tab.diff.as_mut() {
        view.data_request += 1;
    }
    h.run_steps(4);
    assert_eq!(h.state().held.len(), 1);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    click(&mut h, t("diff-annotations-cancel"));
    assert!(shows(&h, t("diff-annotations-checking")));
    let state = h.state_mut();
    state.hold = false;
    let answer = state.held.remove(0)();
    state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    h.run_steps(4);
    // Still those changes: what was found is there, and what was cancelled says so.
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    let cancelled = format!("broken: {}", Failure::Cancelled.text());
    assert!(shows(&h, &cancelled));
    drop(repo);
    Ok(())
}

#[test]
fn the_changes_since_a_commit_are_followed_too() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-since", |repo, two| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        Ok(DiffKey::Range {
            from: two,
            to: None,
            path: "src/lib.rs".into(),
        })
    })?;
    trust(&mut h);
    click(&mut h, t("diff-annotations-run"));
    h.run_steps(4);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    write(&repo, "src/lib.rs", "fn a() {\n    3\n}\n")?;
    read_again(&mut h);
    assert!(shows(&h, t("diff-annotations-run-again")));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    Ok(())
}

#[test]
fn a_conflict_since_is_said_and_analyzers_can_be_run_once_it_is_gone() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-then-conflict", |repo, _| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        Ok(work("src/lib.rs", Area::Unstaged))
    })?;
    trust(&mut h);
    click(&mut h, t("diff-annotations-run"));
    h.run_steps(4);
    let blob = repo.git(&["rev-parse", "HEAD:src/lib.rs"])?;
    let entry = |stage| format!("100644 {} {stage}\tclash\n", blob.trim());
    let entries = entry(1) + &entry(2) + &entry(3);
    crate::git::run_input(
        Some(repo.path()),
        &["update-index", "--index-info"],
        &entries,
    )?;
    read_again(&mut h);
    let conflicts = crate::i18n::text("backend-index-has-conflicts");
    let unchecked =
        crate::i18n::message("diff-annotations-unchecked", &[("why", conflicts.into())]);
    assert!(shows(&h, &unchecked));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    // Gone: these are still the changes.
    repo.git(&["update-index", "--force-remove", "clash"])?;
    read_again(&mut h);
    assert!(shows(&h, &said("diff-annotations-current", "unstaged")));

    // Asked for while there are some: why it wasn't run is said until the changes are others.
    crate::git::run_input(
        Some(repo.path()),
        &["update-index", "--index-info"],
        &entries,
    )?;
    read_again(&mut h);
    click(&mut h, t("diff-annotations-run-again"));
    h.run_steps(4);
    let why = Failure::NotRun(conflicts.into());
    assert!(shows(&h, &format!("fake: {}", why.text())));
    repo.git(&["update-index", "--force-remove", "clash"])?;
    read_again(&mut h);
    assert!(shows(&h, &said("diff-annotations-not-run", "unstaged")));
    Ok(())
}

#[test]
fn a_file_trusted_again_shows_its_run_once_the_changes_were_looked_at() -> Result<(), String> {
    let (repo, mut h) = harness_of("changes-retrusted", |repo, _| {
        write(repo, "src/lib.rs", "fn a() {\n    2\n}\n")?;
        // Changing it is no change to analyze.
        write(repo, ".git/info/exclude", ".gitcraft\n")?;
        repo.git(&["rm", "-q", "--cached", "-r", ".gitcraft"])?;
        Ok(work("src/lib.rs", Area::Unstaged))
    })?;
    trust(&mut h);
    click(&mut h, t("diff-annotations-run"));
    h.run_steps(4);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    // Another file is trusted, then the first one again.
    let file = repo.path().join(config::FILE);
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    for text in [text.replace("exit 2", "exit 3"), text] {
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        read_again(&mut h);
        trust(&mut h);
        h.run_steps(4);
        assert!(!shows(&h, t("diff-annotations-checking")));
    }
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    Ok(())
}
