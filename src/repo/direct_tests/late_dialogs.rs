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
        || {
            Action::Dco(DcoAct::PlanFix {
                base: "main".into(),
                head: head.clone(),
            })
        },
        |dialog| matches!(dialog, Dialog::Confirm { .. }),
        "Sign off",
    )?;
    checks(
        path,
        || Action::Rewrite(crate::repo::rewrite::RewriteAct::FoldInto(before.clone())),
        |dialog| matches!(dialog, Dialog::Fold(_)),
        "Fold into",
    )?;
    // Listed before HEAD leaves commits no branch has.
    git::run(Some(path), &["reset", "-q", "--hard"])?;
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

/// The push that follows an operation starts with its review. With a dialog open it isn't
/// started, rather than reviewed in that dialog's place.
#[test]
fn a_push_that_follows_an_operation_is_not_reviewed_over_another_dialog() {
    let ctx = egui::Context::default();
    for other in [false, true] {
        let mut tab = RepoTab::new_deferred("/recording-only/push-after".into(), &ctx);
        tab.busy_op = Some("Tag v1".into());
        tab.preflight_after = Some((
            "Tag v1".into(),
            PendingOp {
                label: "Push after Tag v1".into(),
                ops: ops(&[&["push", "origin", "refs/tags/v1"]]),
                refresh: Refresh::All,
                kind: OpKind::plain(),
                quiet: false,
            },
        ));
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
        assert_eq!(is_typed(&tab), other);
        let reviews = matches!(&*tab.dialog, Some(Dialog::PushLoading { .. }));
        assert_eq!(reviews, !other, "{}", said(&tab));
        assert_eq!(tab.preflight_pending.is_some(), !other);
        assert!(tab.preflight_after.is_none() && tab.busy_op.is_none());
        assert_eq!(said(&tab).contains("another dialog was open"), other);
    }
}
