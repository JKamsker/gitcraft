//! Adding a worktree on a remote-tracking branch, through the dialog and the operation worker.

use crate::git::{self, fixture::Repo};
use crate::repo::{Action, Dialog, OpKind, RepoTab, operations::run_steps};
use egui_kittest::kittest::Queryable;

/// Shows `tab`'s dialog, clicks the labels in `clicks` in turn, and returns what it asked for.
fn click_through(tab: &mut RepoTab, clicks: &[&str]) -> Vec<Action> {
    let actions = std::cell::RefCell::new(Vec::new());
    let mut harness = egui_kittest::Harness::builder()
        .with_size([700.0, 900.0])
        .build_ui(|ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::theme::install_fonts(ui.ctx());
            } else {
                tab.dialogs(ui.ctx(), &mut actions.borrow_mut());
            }
        });
    harness.run();
    for label in clicks {
        harness.get_by_label(label).click();
        harness.run();
    }
    drop(harness);
    actions.into_inner()
}

#[test]
fn a_remote_branch_gets_a_worktree_on_a_new_local_branch_tracking_it() -> Result<(), String> {
    let repo = Repo::new("worktree-remote-branch")?;
    repo.commit("base", &[])?;
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://example.invalid/repo.git",
    ])?;
    repo.git(&["update-ref", "refs/remotes/origin/feat/topic", "HEAD"])?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(repo.dir.clone(), &ctx);
    tab.refs = git::refs(repo.path())?;
    tab.worktrees = git::worktree_list(repo.path(), None)?;
    tab.remotes = git::remotes(repo.path())?;
    tab.open_dialog(
        Dialog::add_worktree(repo.path(), Some("origin/feat/topic"), "HEAD"),
        &ctx,
    );
    // Named after the local branch, not the remote one.
    let Some(Dialog::AddWorktree { path, .. }) = &*tab.dialog else {
        return Err("Worktree dialog was not opened".to_owned());
    };
    let path = path.replace('\\', "/");
    assert!(
        path.ends_with("/feat/topic") && !path.contains("origin"),
        "{path}"
    );
    let actions = click_through(&mut tab, &["Inside repository", "Add"]);
    let [Action::Ops { ops, .. }] = actions.as_slice() else {
        return Err("The dialog did not submit the worktree operation".to_owned());
    };
    run_steps(repo.path(), ops, OpKind::plain(), None).0?;
    assert!(repo.dir.join(".worktrees/feat/topic/.git").is_file());
    assert_eq!(
        repo.git(&["rev-parse", "--abbrev-ref", "feat/topic@{upstream}"])?
            .trim(),
        "origin/feat/topic"
    );
    Ok(())
}

#[test]
fn a_branch_checked_out_already_cannot_be_added_again() -> Result<(), String> {
    let repo = Repo::new("worktree-remote-busy")?;
    repo.commit("base", &[])?;
    let current = repo.git(&["branch", "--show-current"])?.trim().to_owned();
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(repo.dir.clone(), &ctx);
    tab.refs = git::refs(repo.path())?;
    tab.worktrees = git::worktree_list(repo.path(), None)?;
    tab.open_dialog(
        Dialog::add_worktree(repo.path(), Some(&current), "HEAD"),
        &ctx,
    );
    let actions = click_through(&mut tab, &["Add"]);
    assert!(actions.is_empty(), "a busy branch must not submit");
    Ok(())
}
