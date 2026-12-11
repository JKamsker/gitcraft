//! What creating or renaming a branch, or creating a tag, runs, and how it is undone and redone.
//! The steps are typed (`OperationPlan`), and saved as the argv they encode to.

use crate::repo::Undo;
use crate::repo::operations::OperationPlan;

/// What a dialog runs, and how it is undone and redone.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Planned {
    pub ops: Vec<Vec<String>>,
    pub undo: Undo,
}

/// Creating the branch `name` at `at`, and with `checkout` switching to it from `previous`.
pub(super) fn create_branch(name: &str, at: &str, checkout: bool, previous: &str) -> Planned {
    let create = if checkout {
        OperationPlan::default().git(&["switch", "-c", name, at])
    } else {
        OperationPlan::default().git(&["branch", name, at])
    };
    Planned {
        ops: create.encode(),
        undo: Undo::Custom {
            undo: create_branch_undo(name, at, checkout, previous),
            redo: create.encode(),
        },
    }
}

/// How creating the branch `name` at the commit `at` (and checking it out, from `previous`) is
/// undone: back to `previous`, and the branch deleted while it is still at `at`. Commits made on
/// it since (in the terminal: undoing one made here comes first) are on no other branch, and
/// `branch -D` would throw them away.
pub(in crate::repo) fn create_branch_undo(
    name: &str,
    at: &str,
    checkout: bool,
    previous: &str,
) -> Vec<Vec<String>> {
    // Checked first, so that a refused undo hasn't switched the checkout already.
    let mut undo = OperationPlan::default().expect_ref_at(&format!("refs/heads/{name}"), at);
    if checkout && !previous.is_empty() {
        // `--`: `previous` is a branch or a commit, never a file of that name to check out.
        undo = undo.git(&["checkout", previous, "--"]);
    }
    // `branch -D` rather than deleting the ref: its upstream and other settings go too (a
    // branch pushed meanwhile would otherwise track that again once made anew under the name),
    // and git refuses while a worktree has it checked out. The check above keeps its commits.
    undo.git(&["branch", "-D", "--", name]).encode()
}

/// Creating the tag `name` at `at`, annotated with `message` when it has one (trimmed), and
/// pushed to `push_to` when given.
pub(super) fn tag(name: &str, at: &str, message: &str, push_to: Option<&str>) -> Planned {
    let message = message.trim();
    let annotate: &[&str] = if message.is_empty() {
        &[]
    } else {
        &["-a", "-m", message]
    };
    let create = OperationPlan::default().git(&[&["tag"][..], annotate, &[name, at]].concat());
    let mut steps = create.clone();
    if let Some(remote) = push_to {
        steps = steps.git(&["push", remote, &format!("refs/tags/{name}")]);
    }
    // Undo and redo leave the remote alone: a pushed tag stays there.
    Planned {
        ops: steps.encode(),
        undo: Undo::Custom {
            undo: OperationPlan::default().git(&["tag", "-d", name]).encode(),
            redo: create.encode(),
        },
    }
}

/// Renaming the branch `old` to `new`. `children`: the layers of stacks based on it, which
/// follow it to its new name (and back on undo).
pub(super) fn rename_branch(old: &str, new: &str, children: &[String]) -> Planned {
    // The stack's config steps are not built typed yet: kept as they encode them.
    let rename = |from: &str, to: &str| {
        OperationPlan::default()
            .git(&["branch", "-m", from, to])
            .encoded(crate::git::stack::reparent_ops(children, to))
    };
    Planned {
        ops: rename(old, new).encode(),
        undo: Undo::Custom {
            undo: rename(new, old).encode(),
            redo: rename(old, new).encode(),
        },
    }
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
