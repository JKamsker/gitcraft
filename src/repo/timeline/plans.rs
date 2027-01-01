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

/// The saved `steps`, whose inverse is `inverse`, as they run now: those an earlier version saved
/// could lose something. `git reset --merge` throws away what is staged, a plain checkout
/// replaces ignored files, and a branch was deleted wherever it had got to.
pub(super) fn safe_steps(steps: &[Vec<String>], inverse: &[Vec<String>]) -> Vec<Vec<String>> {
    if let ([delete], [make]) = (steps, inverse)
        && let (["branch", "-D", name], ["branch", made, commit]) =
            (words(delete).as_slice(), words(make).as_slice())
        && name == made
    {
        return OperationPlan::default()
            .expect_ref_at(&format!("refs/heads/{name}"), commit)
            .git(&["branch", "-D", "--", name])
            .encode();
    }
    let mut steps = steps.to_vec();
    for step in &mut steps {
        let (merges, overwrites) = match words(step).as_slice() {
            ["reset", "--merge", _] => (true, false),
            ["checkout", _, "--"] | ["checkout", "-b", ..] | ["switch", "-c", ..] => (false, true),
            _ => (false, false),
        };
        if merges {
            "--keep".clone_into(&mut step[1]);
        } else if overwrites {
            step.insert(1, "--no-overwrite-ignore".to_owned());
        }
    }
    steps
}

fn words(step: &[String]) -> Vec<&str> {
    step.iter().map(String::as_str).collect()
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
