//! The steps of rewriting the checked-out branch, and how they are undone. Each runs only while
//! `branch` (a full ref, empty when HEAD is detached: see `RepoTab::checked_out_ref`) is still
//! what is checked out: another branch at the same commit passes a check of HEAD's commit.
use crate::repo::Undo;
use crate::repo::operations::OperationPlan;

/// The rewrite `command` (a rebase whose todo list replaces the commits read), run only while
/// `branch` is checked out and HEAD is still at `head`, where those commits were read.
pub(in crate::repo) fn guarded_rewrite(
    branch: &str,
    head: &str,
    command: Vec<String>,
) -> Vec<Vec<String>> {
    OperationPlan::default()
        .expect_checkout(branch, head)
        .git(&command)
        .encode()
}

/// Amends the latest commit `hash` with `message` only, whatever is staged. HEAD as the last
/// read saw it: a commit made since (in the terminal) is not the one whose message this is, and
/// must not get it. For Gerrit, the amend keeps the change's id.
pub(super) fn amend_message_steps(
    branch: &str,
    hash: &str,
    message: &str,
    gerrit: bool,
) -> Vec<Vec<String>> {
    let (subject, body) = message.split_once("\n\n").unwrap_or((message, ""));
    let mut amend = vec![
        "commit",
        "--amend",
        "--only",
        "--allow-empty",
        "-m",
        subject,
    ];
    if !body.is_empty() {
        amend.extend(["-m", body]);
    }
    let checked = OperationPlan::default().expect_checkout(branch, hash);
    if gerrit {
        checked.gerrit_amend(&amend)
    } else {
        checked.git(&amend)
    }
    .encode()
}

/// A plain rebase of what is checked out (at `head`) onto the commit `onto`.
pub(super) fn plain_rebase_steps(branch: &str, head: &str, onto: &str) -> Vec<Vec<String>> {
    OperationPlan::default()
        .expect_checkout(branch, head)
        .git(&["rebase", "--end-of-options", onto])
        .encode()
}

/// How to undo a rebase that moved other branches along (`refs`: their commit before, the
/// ref): HEAD's branch reset to `head`, each moved back, each refusing unless still where the
/// rebase left it. Redo runs the same rebase again (`steps`), from where it started.
pub(super) fn moved_refs_undo(
    branch: &str,
    head: &str,
    refs: &[(String, String)],
    steps: &[Vec<String>],
) -> Undo {
    let mut undo = OperationPlan::default()
        .expect_symref("HEAD", branch)
        .expect_ref("HEAD");
    let mut redo = OperationPlan::default();
    for (before, name) in refs {
        undo = undo.expect_ref(name);
        redo = redo.expect_ref_at(name, before);
    }
    undo = undo.git(&["reset", "-q", "--keep", head]);
    for (before, name) in refs {
        undo = undo.git(&["update-ref", name, before]);
    }
    Undo::Custom {
        undo: undo.encode(),
        // The checks and rebase that just ran, as they were saved.
        redo: redo.encoded(steps.iter().cloned()).encode(),
    }
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
