//! What resolving a conflicted file runs.
use crate::repo::diff::literal_path;
use crate::repo::operations::git_ops;

/// Takes one side (`--ours` or `--theirs`) of the whole file `path`, and stages it.
pub(super) fn take_side_steps(side: &str, path: &str) -> Vec<Vec<String>> {
    git_ops(&[
        // Not `--literal-pathspecs`: checkout runs the post-checkout hook.
        &["checkout", side, "--", &literal_path(path)],
        &["--literal-pathspecs", "add", "--", path],
    ])
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
