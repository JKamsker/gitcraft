//! What the timeline's own branch steps run, and how they are undone and redone: a branch made
//! at a branch's old tip, and the branch "Remove this, keep later work" plays the later work on.

use crate::repo::operations::expect_ref_at;
use crate::repo::{Undo, ops};

/// Making the branch `name` at `commit`, and how that is undone (deleted) and redone.
pub(super) fn branch_at(name: &str, commit: &str) -> (Vec<Vec<String>>, Undo) {
    let undo = Undo::Custom {
        undo: ops(&[&["branch", "-D", name]]),
        redo: ops(&[&["branch", name, commit]]),
    };
    (ops(&[&["branch", name, commit]]), undo)
}

/// How the branch `branch` a removal made at `tip` is undone (deleted, while it is still at
/// `tip`) and redone (made there again): (undo, redo).
pub(super) fn replayed_branch_undo(
    branch: &str,
    tip: &str,
) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let undo = [expect_ref_at(&format!("refs/heads/{branch}"), tip)]
        .into_iter()
        .chain(ops(&[&["branch", "-D", "--", branch]]))
        .collect();
    (undo, ops(&[&["branch", "--", branch, tip]]))
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
