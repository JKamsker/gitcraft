//! Typed row outcomes and staging/discard command construction.

use super::*;
use crate::repo::operations::OperationPlan;

pub(super) enum RowClick {
    None,
    Open,
    Button(usize),
    /// Ctrl+click (Cmd on macOS): picked to stash, or unpicked.
    Pick,
}

/// Runs the Git commands `steps`, in order, then re-reads the status.
pub(in crate::repo) fn stage_action(label: &str, steps: Vec<Vec<&str>>) -> Action {
    let plan = steps
        .iter()
        .fold(OperationPlan::default(), |plan, step| plan.git(step));
    Action::Ops {
        label: label.to_owned(),
        ops: plan.encode(),
        refresh: Refresh::Status,
    }
}

/// `git reset` of every path, or `git rm --cached` of them all before the first commit (no
/// HEAD to reset to).
pub(super) fn unstage_all_args(head: &str) -> Vec<&'static str> {
    if head.is_empty() {
        vec![
            "--literal-pathspecs",
            "rm",
            "--cached",
            "-r",
            "-q",
            "--",
            ".",
        ]
    } else {
        // With a path: a bare `reset` would also end the merge or cherry-pick in progress
        // (MERGE_HEAD gone, and its commit no merge).
        vec!["--literal-pathspecs", "reset", "-q", "--", "."]
    }
}

pub(in crate::repo) fn discard_dialog(f: &StatusFile) -> Dialog {
    if f.area == Area::Untracked {
        Dialog::confirm(
            "Delete new file",
            crate::i18n::message("repo-core-0852", &[("path", f.path.to_string().into())]),
            crate::i18n::text("repo-core-0853"),
            discard_steps(f),
            None,
        )
        .refresh(Refresh::Status)
        .preview(
            crate::git::PreviewAsk::files(vec![f.path.clone()]),
            String::new(),
        )
        .files_heading(crate::i18n::text("repo-core-0855"))
    } else {
        Dialog::confirm(
            "Discard changes",
            crate::i18n::message("repo-core-0857", &[("path", f.path.to_string().into())]),
            crate::i18n::text("repo-core-0858"),
            discard_steps(f),
            None,
        )
        .refresh(Refresh::Status)
        .preview(
            crate::git::PreviewAsk::files(vec![f.path.clone()]),
            String::new(),
        )
        .files_heading(crate::i18n::text("repo-core-0860"))
    }
}

/// What discarding `f` runs: a new file is deleted (`git clean`), a changed one is restored.
fn discard_steps(f: &StatusFile) -> Vec<Vec<String>> {
    let plan = OperationPlan::default();
    if f.area == Area::Untracked {
        plan.git(&["--literal-pathspecs", "clean", "-f", "-q", "--", &f.path])
    } else {
        // Not `--literal-pathspecs`: restore runs the post-checkout hook, which would get it.
        plan.git(&["restore", "--", &literal_path(&f.path)])
    }
    .encode()
}

#[cfg(test)]
mod argv_tests;
