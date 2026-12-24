//! The dialog that adds a worktree, on a branch of its own in a folder of its own.

use egui::{RichText, Ui};

use crate::git;
use crate::repo::commands::remote_start;
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Refresh};
use crate::theme::Tokens;

use super::branch_search::branch_search;
use super::worktree_branch::{Branches, Checkout};
use super::{Dialog, Outcome, buttons, dash_spaces, field, title, usable};

impl Dialog {
    /// A folder under this repository's root, retaining the branch's namespace.
    pub(in crate::repo) fn suggest_path(&mut self, branches: &Branches) {
        if let Dialog::AddWorktree {
            repo,
            root,
            path,
            path_edited: false,
            new_branch,
            branch,
            new_name,
            ..
        } = self
        {
            let name = folder_name(branches, *new_branch, branch, new_name);
            *path = suggested_folder(repo, root, &name);
        }
    }
}

/// The branch a worktree's folder is named after: the new one, or the local one checked out.
fn folder_name(branches: &Branches, new_branch: bool, branch: &str, new_name: &str) -> String {
    if new_branch {
        new_name.to_owned()
    } else {
        branches.local_name(branch)
    }
}

/// A worktree on an existing branch out of `branches` (a remote-tracking one checked out as a
/// new local branch tracking it), or on a new one from `base` (the commit, and how to show it).
#[allow(clippy::too_many_arguments)]
pub(super) fn add_worktree(
    ui: &mut Ui,
    repo: &std::path::Path,
    root: &mut String,
    enter: bool,
    branches: &Branches,
    path: &mut String,
    path_edited: &mut bool,
    new_branch: &mut bool,
    branch: &mut String,
    new_name: &mut String,
    (base, base_label): (&str, &str),
    focus: &mut bool,
) -> Outcome {
    let t = Tokens::get(ui.ctx());
    title(
        ui,
        crate::i18n::text("repo-core-1535"),
        crate::i18n::text("repo-core-1536"),
        &t,
    );
    let mut changed = false;
    ui.horizontal(|ui| {
        changed |= ui
            .radio_value(new_branch, false, crate::i18n::text("repo-core-1537"))
            .changed();
        changed |= ui
            .radio_value(new_branch, true, crate::i18n::text("repo-core-1538"))
            .changed();
    });
    ui.add_space(4.0);
    let mut enter = enter;
    if *new_branch {
        changed |= new_branch_field(ui, new_name, base_label, focus);
    } else {
        let picked = branch_search(ui, branch, &branches.choices(), enter, focus);
        changed |= picked.changed;
        enter &= !picked.took_enter;
        checkout_note(ui, &branches.resolve(branch), branch);
    }
    ui.add_space(8.0);
    let mut root_edited = false;
    ui.label(
        RichText::new(crate::i18n::text("repo-core-1539"))
            .color(t.text_dim)
            .small(),
    );
    folder_field(
        ui,
        repo,
        root,
        &mut root_edited,
        crate::i18n::text("repo-core-1540"),
    );
    ui.horizontal(|ui| {
        if ui
            .small_button(crate::i18n::text("repo-core-1541"))
            .clicked()
        {
            *root = crate::remote::git_path(&git::default_worktree_root(repo));
            root_edited = true;
        }
        if ui
            .small_button(crate::i18n::text("repo-core-1542"))
            .clicked()
        {
            *root = ".worktrees".to_owned();
            root_edited = true;
        }
    });
    ui.label(
        RichText::new(crate::i18n::text("repo-core-1544"))
            .color(t.text_faint)
            .small(),
    );
    ui.label(
        RichText::new(crate::i18n::text("repo-core-1545"))
            .color(t.text_faint)
            .small(),
    );
    let resolved_root = git::resolve_worktree_root(repo, root);
    if let Err(why) = &resolved_root {
        ui.colored_label(t.danger, why);
    }
    if root_edited {
        *path_edited = false;
    }
    if (changed || root_edited) && !*path_edited {
        let name = folder_name(branches, *new_branch, branch, new_name);
        *path = suggested_folder(repo, root, &name);
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(crate::i18n::text("repo-core-1546"))
            .color(t.text_dim)
            .small(),
    );
    folder_field(
        ui,
        repo,
        path,
        path_edited,
        crate::i18n::text("repo-core-1546"),
    );
    if *path_edited
        && ui
            .small_button(crate::i18n::text("repo-core-1547"))
            .clicked()
    {
        *path_edited = false;
        let name = folder_name(branches, *new_branch, branch, new_name);
        *path = suggested_folder(repo, root, &name);
    }
    // As git of the repository's machine takes it (a path there, for one elsewhere).
    let folder = git::resolve_worktree_root(repo, path).map(|p| crate::remote::git_path(&p));
    if let (Err(why), true) = (&folder, usable(path)) {
        ui.colored_label(t.danger, why);
    }
    ui.add_space(12.0);
    let checkout = branches.resolve(branch);
    let name_ok = if *new_branch {
        usable(new_name)
    } else {
        match &checkout {
            Checkout::Local(name) => usable(name),
            Checkout::Track { local, remote } => usable(local) && usable(remote),
            Checkout::Busy(_) | Checkout::Unknown => false,
        }
    };
    let valid = name_ok && usable(path) && folder.is_ok() && resolved_root.is_ok();
    buttons(
        ui,
        crate::i18n::text("repo-core-0976"),
        valid,
        enter,
        || {
            let path = folder.clone().unwrap_or_default();
            let args: Vec<String> = match (*new_branch, &checkout) {
                (true, _) => vec![
                    "worktree".into(),
                    "add".into(),
                    "-b".into(),
                    new_name.trim().to_owned(),
                    "--".into(),
                    path.clone(),
                    base.to_owned(),
                ],
                // Named here, as checking it out here would name it, whatever git makes of it.
                (false, Checkout::Track { local, remote }) => vec![
                    "worktree".into(),
                    "add".into(),
                    "--track".into(),
                    "-b".into(),
                    local.clone(),
                    "--".into(),
                    path.clone(),
                    remote_start(remote),
                ],
                (false, _) => vec![
                    "worktree".into(),
                    "add".into(),
                    "--".into(),
                    path.clone(),
                    branches.local_name(branch),
                ],
            };
            Action::Ops {
                label: "Add worktree".to_owned(),
                ops: OperationPlan::default()
                    .git(&[
                        "config",
                        "--local",
                        "--",
                        git::WORKTREE_ROOT_KEY,
                        root.trim(),
                    ])
                    .git(&args)
                    .encode(),
                refresh: Refresh::All,
            }
        },
    )
}

/// Suggest a branch subfolder using the root resolved from the main checkout.
fn suggested_folder(repo: &std::path::Path, root: &str, name: &str) -> String {
    git::resolve_worktree_root(repo, root)
        .map(|root| crate::remote::git_path(&git::branch_worktree_folder(&root, name)))
        .unwrap_or_default()
}

/// The name of the new branch, and where it starts. Whether the name changed.
fn new_branch_field(ui: &mut Ui, new_name: &mut String, base: &str, focus: &mut bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let edit = field(ui, new_name, "feature/my-branch", focus);
    dash_spaces(new_name);
    ui.label(
        RichText::new(crate::i18n::message(
            "repo-core-1549",
            &[("base", base.to_string().into())],
        ))
        .color(t.text_faint)
        .small(),
    );
    edit.changed()
}

/// What adding the worktree on the typed `branch` does, when it is more than checking out a
/// local branch: making one tracking a remote branch, or nothing, for a branch that is checked
/// out already or isn't one.
fn checkout_note(ui: &mut Ui, checkout: &Checkout, branch: &str) {
    let t = Tokens::get(ui.ctx());
    let (text, color) = match checkout {
        Checkout::Local(_) => return,
        Checkout::Track { local, remote } => (
            crate::i18n::message(
                "worktree-branch-tracks",
                &[
                    ("local", local.to_string().into()),
                    ("remote", remote.to_string().into()),
                ],
            ),
            t.text_faint,
        ),
        Checkout::Busy(name) => (
            crate::i18n::message(
                "worktree-branch-busy",
                &[("branch", name.to_string().into())],
            ),
            t.danger,
        ),
        Checkout::Unknown if branch.trim().is_empty() => return,
        Checkout::Unknown => (
            crate::i18n::message(
                "worktree-branch-unknown",
                &[("name", branch.trim().to_string().into())],
            ),
            t.danger,
        ),
    };
    ui.label(RichText::new(text).color(color).small());
}

/// Where the worktree goes, typed or picked (picked only where this machine can see the
/// repository's folders: here, or in WSL).
fn folder_field(
    ui: &mut Ui,
    repo: &std::path::Path,
    path: &mut String,
    path_edited: &mut bool,
    title: &str,
) {
    ui.horizontal(|ui| {
        let edit = ui.add(
            egui::TextEdit::singleline(path)
                .desired_width(ui.available_width() - 90.0)
                .margin(egui::Margin::symmetric(8, 6)),
        );
        if edit.changed() {
            *path_edited = true;
        }
        let can_pick = crate::remote::openable_here(repo).is_ok();
        if ui
            .add_enabled(
                can_pick,
                egui::Button::new(crate::i18n::text("repo-core-0300"))
                    .min_size(egui::vec2(80.0, 28.0)),
            )
            .on_disabled_hover_text(crate::i18n::text("repo-core-1553"))
            .clicked()
            && let Some(dir) = rfd::FileDialog::new().set_title(title).pick_folder()
        {
            // In WSL, a path there when it is of the repository's distribution; one of another
            // stays as picked, so the field says why it can't be used (see `folder_for_git`).
            let picked = dir.display().to_string();
            *path = if crate::remote::is_remote(repo) {
                crate::remote::folder_for_git(repo, &picked).unwrap_or(picked)
            } else {
                picked
            };
            *path_edited = true;
        }
    });
}

#[cfg(test)]
#[path = "worktree_remote_tests.rs"]
mod remote_tests;
