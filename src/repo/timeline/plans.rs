//! What the timeline's own branch steps run, and how they are undone and redone: a branch made
//! at a branch's old tip, and the branch "Remove this, keep later work" plays the later work on.
//! The steps are typed (`OperationPlan`), and saved as the argv they encode to.

use crate::repo::Undo;
use crate::repo::operations::OperationPlan;

/// Making the branch `name` at `commit`, and how that is undone (deleted, while it is still at
/// `commit`: commits made on it since may be on no other branch) and redone.
pub(super) fn branch_at(name: &str, commit: &str) -> (Vec<Vec<String>>, Undo) {
    let make = OperationPlan::default().git(&["branch", name, commit]);
    let undo = Undo::Custom {
        undo: OperationPlan::default()
            .expect_ref_at(&format!("refs/heads/{name}"), commit)
            .git(&["branch", "-D", "--", name])
            .encode(),
        redo: make.encode(),
    };
    (make.encode(), undo)
}

/// How the branch `branch` a removal made at `tip` is undone (deleted, while it is still at
/// `tip`) and redone (made there again): (undo, redo).
pub(super) fn replayed_branch_undo(
    branch: &str,
    tip: &str,
) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let undo = OperationPlan::default()
        .expect_ref_at(&format!("refs/heads/{branch}"), tip)
        .git(&["branch", "-D", "--", branch]);
    let redo = OperationPlan::default().git(&["branch", "--", branch, tip]);
    (undo.encode(), redo.encode())
}

/// The saved `steps` as they run now: those an earlier version saved could lose something.
/// `git reset --merge` throws away what is staged, and a plain checkout replaces ignored files.
pub(super) fn safe_steps(steps: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut steps = steps.to_vec();
    for step in &mut steps {
        match step.as_mut_slice() {
            [reset, mode, _] if reset == "reset" && mode == "--merge" => {
                "--keep".clone_into(mode);
            }
            [checkout, _, end] if checkout == "checkout" && end == "--" => {
                step.insert(1, "--no-overwrite-ignore".to_owned());
            }
            _ => {}
        }
    }
    steps
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
