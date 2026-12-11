//! What creating or renaming a branch, or creating a tag, runs, and how it is undone and redone.

use crate::repo::Undo;
use crate::repo::operations::expect_ref_at;

/// What a dialog runs, and how it is undone and redone.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Planned {
    pub ops: Vec<Vec<String>>,
    pub undo: Undo,
}

/// Creating the branch `name` at `at`, and with `checkout` switching to it from `previous`.
pub(super) fn create_branch(name: &str, at: &str, checkout: bool, previous: &str) -> Planned {
    let args: Vec<String> = if checkout {
        vec!["switch".into(), "-c".into(), name.to_owned(), at.to_owned()]
    } else {
        vec!["branch".into(), name.to_owned(), at.to_owned()]
    };
    Planned {
        ops: vec![args.clone()],
        undo: Undo::Custom {
            undo: create_branch_undo(name, at, checkout, previous),
            redo: vec![args],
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
    let mut undo = vec![expect_ref_at(&format!("refs/heads/{name}"), at)];
    if checkout && !previous.is_empty() {
        // `--`: `previous` is a branch or a commit, never a file of that name to check out.
        undo.push(vec![
            "checkout".to_owned(),
            previous.to_owned(),
            "--".to_owned(),
        ]);
    }
    // `branch -D` rather than deleting the ref: its upstream and other settings go too (a
    // branch pushed meanwhile would otherwise track that again once made anew under the name),
    // and git refuses while a worktree has it checked out. The check above keeps its commits.
    undo.push(vec![
        "branch".to_owned(),
        "-D".to_owned(),
        "--".to_owned(),
        name.to_owned(),
    ]);
    undo
}

/// Creating the tag `name` at `at`, annotated with `message` when it has one (trimmed), and
/// pushed to `push_to` when given.
pub(super) fn tag(name: &str, at: &str, message: &str, push_to: Option<&str>) -> Planned {
    let mut create = vec!["tag".to_owned()];
    if !message.trim().is_empty() {
        create.extend(["-a".to_owned(), "-m".to_owned(), message.trim().to_owned()]);
    }
    create.extend([name.to_owned(), at.to_owned()]);
    let mut steps = vec![create.clone()];
    if let Some(remote) = push_to {
        steps.push(vec![
            "push".to_owned(),
            remote.to_owned(),
            format!("refs/tags/{name}"),
        ]);
    }
    Planned {
        ops: steps,
        undo: Undo::Custom {
            undo: vec![vec!["tag".to_owned(), "-d".to_owned(), name.to_owned()]],
            redo: vec![create],
        },
    }
}

/// Renaming the branch `old` to `new`. `children`: the layers of stacks based on it, which
/// follow it to its new name (and back on undo).
pub(super) fn rename_branch(old: &str, new: &str, children: &[String]) -> Planned {
    let rename = |from: &str, to: &str| {
        let mut steps = vec![vec!["branch".into(), "-m".into(), from.into(), to.into()]];
        steps.extend(crate::git::stack::reparent_ops(children, to));
        steps
    };
    Planned {
        ops: rename(old, new),
        undo: Undo::Custom {
            undo: rename(new, old),
            redo: rename(old, new),
        },
    }
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
