//! An answer that comes in the background opens its dialog, but not over one opened since: that
//! one stays as it is, and the status line says that nothing was started.

use std::path::Path;

use crate::git;
use crate::repo::dco::DcoAct;
use crate::repo::messages::record_jobs;
use crate::repo::{Action, Dialog, OpKind, PendingOp, Refresh, RepoTab, ops};

/// `main` with two commits, and `topic`, checked out, with two others after the first. A change
/// is staged.
fn repo() -> Result<tempfile::TempDir, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let run = |args: &[&str]| git::run(Some(dir.path()), args).map(drop);
    run(&["init", "-q", "-b", "main"])?;
    run(&["config", "user.name", "t"])?;
    run(&["config", "user.email", "t@t"])?;
    run(&["config", "commit.gpgsign", "false"])?;
    run(&["commit", "-q", "--allow-empty", "-m", "base"])?;
    run(&["tag", "v1"])?;
    run(&["branch", "topic"])?;
    run(&["commit", "-q", "--allow-empty", "-m", "two"])?;
    run(&["switch", "-q", "topic"])?;
    std::fs::write(dir.path().join("file"), "one\n").map_err(|e| e.to_string())?;
    run(&["add", "file"])?;
    run(&["commit", "-q", "-m", "one"])?;
    run(&["commit", "-q", "--allow-empty", "-m", "another"])?;
    std::fs::write(dir.path().join("file"), "one more\n").map_err(|e| e.to_string())?;
    run(&["add", "file"])?;
    Ok(dir)
}

/// A tab on `dir` that knows where HEAD is.
fn tab(dir: &Path, ctx: &egui::Context) -> Result<RepoTab, String> {
    let mut tab = RepoTab::new_deferred(dir.to_path_buf(), ctx);
    tab.refs.head = git::head(dir);
    let branch = git::run(Some(dir), &["branch", "--show-current"])?;
    tab.refs.current = Some(branch.trim().to_owned()).filter(|b| !b.is_empty());
    tab.identity.name = "t".into();
    tab.identity.email = "t@t".into();
    Ok(tab)
}

/// The dialog the user is in: one that holds something typed.
fn typed() -> Dialog {
    Dialog::create_branch("HEAD", "typed meanwhile")
}

fn is_typed(tab: &RepoTab) -> bool {
    matches!(&*tab.dialog, Some(Dialog::CreateBranch { at_label, .. }) if at_label == "typed meanwhile")
}

fn said(tab: &RepoTab) -> String {
    tab.status
        .as_deref()
        .map_or_else(String::new, |s| s.0.clone())
}

/// Runs `ask` and hands over what its jobs answer, with `open` called before that.
fn answered(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    ask: impl FnOnce(&mut RepoTab, &egui::Context),
    open: impl FnOnce(&mut RepoTab),
) {
    let ((), jobs) = record_jobs(|| ask(tab, ctx));
    let answers: Vec<_> = jobs.into_iter().map(|job| job()).collect();
    open(tab);
    // What an answer starts in turn isn't run.
    record_jobs(|| {
        for answer in answers {
            tab.handle(answer, ctx);
        }
    });
}

/// `action` opens a dialog `which` knows once its answer is in. With another open by then, that
/// one stays, and `label` is said not to have started.
fn checks(
    dir: &Path,
    action: impl Fn() -> Action,
    which: impl Fn(&Dialog) -> bool,
    label: &str,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut free = tab(dir, &ctx)?;
    answered(&mut free, &ctx, |t, ctx| t.apply(action(), ctx), |_| {});
    let opened = free.dialog.as_ref().is_some_and(&which);
    assert!(opened, "{label}: its dialog never opened ({})", said(&free));

    let mut taken = tab(dir, &ctx)?;
    answered(
        &mut taken,
        &ctx,
        |t, ctx| t.apply(action(), ctx),
        |t| t.show_dialog(typed()),
    );
    assert!(is_typed(&taken), "{label}: the dialog open was replaced");
    assert!(taken.busy_op.is_none(), "{label}: something started");
    let status = said(&taken);
    assert!(
        status.starts_with(label) && status.contains("another dialog was open"),
        "{label}: {status}"
    );
    Ok(())
}

fn confirms(title: &str) -> impl Fn(&Dialog) -> bool {
    move |dialog| matches!(dialog, Dialog::Confirm { title: shown, .. } if shown == title)
}

#[test]
fn a_late_answer_leaves_the_dialog_open_by_then_alone() -> Result<(), String> {
    let dir = repo()?;
    let path = dir.path();
    let head = git::head(path);
    let before = git::resolve(path, "HEAD~1")?;
    checks(
        path,
        || Action::Rewrite(crate::repo::rewrite::RewriteAct::FoldInto(before.clone())),
        |dialog| matches!(dialog, Dialog::Fold(_)),
        "Fold into",
    )?;
    git::run(Some(path), &["reset", "-q", "--hard"])?;
    checks(
        path,
        || {
            Action::Dco(DcoAct::PlanFix {
                base: "main".into(),
                head: head.clone(),
            })
        },
        |dialog| matches!(dialog, Dialog::Confirm { .. }),
        "Sign off",
    )?;
    // Listed before HEAD leaves commits no branch has.
    git::run(Some(path), &["switch", "-q", "--detach"])?;
    git::run(
        Some(path),
        &["commit", "-q", "--allow-empty", "-m", "loose"],
    )?;
    checks(
        path,
        || Action::Checkout("main".into()),
        |dialog| matches!(dialog, Dialog::KeepDetached(_)),
        "Checkout main",
    )
}

#[test]
fn a_plain_rebase_read_late_leaves_the_dialog_open_by_then_alone() -> Result<(), String> {
    let dir = repo()?;
    let ctx = egui::Context::default();
    for other in [false, true] {
        let mut tab = tab(dir.path(), &ctx)?;
        answered(
            &mut tab,
            &ctx,
            |t, ctx| t.ask_plain_rebase("main".into(), "Rebase topic onto main".into(), ctx),
            |t| {
                if other {
                    t.show_dialog(typed());
                }
            },
        );
        assert_eq!(is_typed(&tab), other);
        assert_eq!(
            tab.dialog
                .as_ref()
                .is_some_and(confirms("Rebase topic onto main")),
            !other
        );
        assert_eq!(said(&tab).contains("another dialog was open"), other);
    }
    Ok(())
}

/// Read at once for a repository here, and in the background for one on another machine.
#[test]
fn a_tag_and_a_first_commit_are_not_asked_about_over_another_dialog() -> Result<(), String> {
    let dir = repo()?;
    let ctx = egui::Context::default();
    let mut tab = tab(dir.path(), &ctx)?;
    let head = tab.refs.head.clone();
    tab.show_dialog(typed());
    tab.delete_tag("v1".into(), head.clone(), &ctx);
    assert!(is_typed(&tab));
    assert!(
        said(&tab).starts_with("Delete tag v1: not started"),
        "{}",
        said(&tab)
    );
    tab.guide_act(crate::repo::guide::GuideAct::EmptyCommit, &ctx);
    assert!(is_typed(&tab));
    assert!(
        said(&tab).starts_with("Empty first commit: not started"),
        "{}",
        said(&tab)
    );

    tab.close_dialog();
    tab.delete_tag("v1".into(), head, &ctx);
    assert!(tab.dialog.as_ref().is_some_and(confirms("Delete tag")));
    Ok(())
}

/// A push to follow `Tag v1`, or another operation already done.
fn push(label: &str) -> PendingOp {
    PendingOp {
        label: label.into(),
        ops: ops(&[&["push", "origin", "refs/tags/v1"]]),
        refresh: Refresh::All,
        kind: OpKind::plain(),
        quiet: false,
    }
}

fn reviews(tab: &RepoTab) -> bool {
    matches!(&*tab.dialog, Some(Dialog::PushLoading { .. }))
}

/// The push that follows an operation starts with its review. With a dialog open it waits until
/// that one is closed and what it confirmed has run: the operation before it is done, so asking
/// for it again would not push.
#[test]
fn a_push_that_follows_an_operation_waits_for_the_open_dialog() {
    let ctx = egui::Context::default();
    for other in [false, true] {
        let mut tab = RepoTab::new_deferred("/recording-only/push-after".into(), &ctx);
        tab.busy_op = Some("Tag v1".into());
        tab.preflight_after = Some(("Tag v1".into(), push("Push after Tag v1")));
        if other {
            tab.show_dialog(typed());
        }
        record_jobs(|| {
            tab.op_done(
                "Tag v1".into(),
                Ok(String::new()),
                Refresh::All,
                OpKind::plain(),
                false,
                &ctx,
            );
        });
        assert!(tab.preflight_after.is_none() && tab.busy_op.is_none());
        assert_eq!(is_typed(&tab), other);
        assert_eq!(reviews(&tab), !other, "{}", said(&tab));
        if !other {
            continue;
        }
        assert!(tab.preflight_pending.is_none());
        assert_eq!(
            said(&tab),
            "Push after Tag v1: waits until no dialog is open and nothing else runs."
        );
        tab.start_waiting_push(&ctx);
        assert!(is_typed(&tab));
        tab.close_dialog();
        tab.busy_op = Some("Create branch".into());
        tab.start_waiting_push(&ctx);
        assert!(tab.dialog.is_none() && tab.pushes_waiting.len() == 1);
        tab.busy_op = None;
        record_jobs(|| tab.start_waiting_push(&ctx));
        assert!(reviews(&tab) && tab.pushes_waiting.is_empty());
        assert!(
            tab.preflight_pending
                .as_ref()
                .is_some_and(|p| p.label == "Push after Tag v1")
        );
    }
}

/// Nor does it start in between what is about to run, though nothing is running yet, or while an
/// operation that was queued has started first.
#[test]
fn a_push_that_waits_does_not_come_in_between() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/recording-only/push-between".into(), &ctx);
    tab.busy_op = Some("Fetch".into());
    tab.follow_with_push(push("Push after Tag v1"), &ctx);
    assert!(tab.dialog.is_none() && tab.pushes_waiting.len() == 1);
    tab.busy_op = None;
    tab.https_checking = true;
    tab.start_waiting_push(&ctx);
    assert!(tab.dialog.is_none() && tab.pushes_waiting.len() == 1);
    tab.https_checking = false;
    record_jobs(|| tab.start_waiting_push(&ctx));
    assert!(reviews(&tab) && tab.pushes_waiting.is_empty());
}

/// Two that wait are reviewed one after the other, the first one first.
#[test]
fn pushes_that_wait_are_reviewed_one_at_a_time() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/recording-only/pushes-after".into(), &ctx);
    tab.show_dialog(typed());
    tab.follow_with_push(push("Push hotfix 1.0.1"), &ctx);
    tab.follow_with_push(push("Push after Tag v1"), &ctx);
    tab.close_dialog();
    for label in ["Push hotfix 1.0.1", "Push after Tag v1"] {
        record_jobs(|| {
            tab.start_waiting_push(&ctx);
            tab.start_waiting_push(&ctx);
        });
        assert!(reviews(&tab));
        assert!(
            tab.preflight_pending
                .as_ref()
                .is_some_and(|p| p.label == label)
        );
        tab.close_dialog();
    }
    assert!(tab.pushes_waiting.is_empty());
}

/// An undo with a push in it, asked for while the repository was read, comes late too.
#[test]
fn a_late_undo_of_a_push_is_not_reviewed_over_another_dialog() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/recording-only/undo-push".into(), &ctx);
    let undo = crate::repo::state::UndoEntry {
        id: 1,
        agent: None,
        label: "Push".into(),
        undo: ops(&[&["push", "origin", "refs/tags/v1"]]),
        redo: Vec::new(),
        heads: None,
    };
    tab.show_dialog(typed());
    let steps = undo.undo.clone();
    tab.run_ops(
        "Undo Push",
        steps.clone(),
        Refresh::All,
        OpKind::Undo(undo.clone()),
        &ctx,
    );
    assert!(is_typed(&tab) && tab.preflight_pending.is_none());
    assert!(
        said(&tab).starts_with("Undo Push: not started"),
        "{}",
        said(&tab)
    );
    tab.close_dialog();
    record_jobs(|| tab.run_ops("Undo Push", steps, Refresh::All, OpKind::Undo(undo), &ctx));
    assert!(reviews(&tab), "{}", said(&tab));
}
