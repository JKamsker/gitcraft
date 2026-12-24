//! The steps of a history surgery: a prepared rebase with what comes before and after it, and
//! distributing the staged fixes (made here, or by the installed `git-absorb`). Each runs only
//! while `branch` (see `RepoTab::checked_out_ref`) is still checked out, at `head`.
use crate::repo::operations::{OperationPlan, git_op};

/// The rebase `command` between the steps that prepare it (`before`) and finish it (`after`).
pub(super) fn around(
    branch: &str,
    head: &str,
    before: Vec<Vec<String>>,
    command: Vec<String>,
    after: Vec<Vec<String>>,
) -> Vec<Vec<String>> {
    OperationPlan::default()
        .expect_checkout(branch, head)
        .git_all(before)
        .git(&command)
        .git_all(after)
        .encode()
}

/// Takes the commit the rebase picked last back out of the branch, its changes staged.
pub(super) fn unstack_moved() -> Vec<Vec<String>> {
    git_op(&["reset", "--soft", "HEAD^"])
}

/// Moves the branch to `new_head`, the commits with the fixes in them, only while what is
/// staged is still the tree `staged` they were made from.
pub(super) fn distribute_steps(
    branch: &str,
    head: &str,
    staged: &str,
    new_head: &str,
) -> Vec<Vec<String>> {
    let why = "gitcraft: distribute staged fixes";
    OperationPlan::default()
        .expect_checkout(branch, head)
        .git(&["diff", "--cached", "--quiet", staged, "--"])
        .git(&["update-ref", "-m", why, "HEAD", new_head, head])
        .encode()
}

/// The installed `git-absorb`, whose rebase takes the todo list as it is, whatever editor the
/// user's config sets.
pub(super) fn git_absorb_steps(branch: &str, head: &str) -> Vec<Vec<String>> {
    OperationPlan::default()
        .expect_checkout(branch, head)
        .git(&["-c", "sequence.editor=true", "absorb", "--and-rebase"])
        .encode()
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
