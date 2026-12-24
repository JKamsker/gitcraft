//! What the sidebar's tag, worktree and remote menus run, and how deleting a tag is undone.
//! The steps are typed (`OperationPlan`), and saved as the argv they encode to.

use crate::repo::Undo;
use crate::repo::operations::OperationPlan;

/// The one Git step `args`.
fn git(args: &[&str]) -> Vec<Vec<String>> {
    OperationPlan::default().git(args).encode()
}

/// Pushing the tag `name` to `remote`.
pub(super) fn push_tag(remote: &str, name: &str) -> Vec<Vec<String>> {
    git(&["push", remote, &format!("refs/tags/{name}")])
}

/// Deleting the tag `name` on `remote`.
pub(super) fn delete_remote_tag(remote: &str, name: &str) -> Vec<Vec<String>> {
    git(&["push", remote, "--delete", &format!("refs/tags/{name}")])
}

/// Deleting the tag `name`, only while it still points at `object` (what the menu saw): one
/// replaced since (by a fetch, while the dialog is open) is not the one asked about, nor what
/// undoing would bring back.
pub(super) fn delete_tag(name: &str, object: Option<&str>) -> Vec<Vec<String>> {
    match object {
        Some(object) => git(&["update-ref", "-d", &format!("refs/tags/{name}"), object]),
        None => git(&["tag", "-d", "--", name]),
    }
}

/// How deleting the tag `name` that points at `object` is undone: the tag made again pointing at
/// that same object. For an annotated tag, that is its tag object, still there once the tag is
/// gone: made at the commit instead, it would come back a lightweight tag, message lost.
pub(super) fn delete_tag_undo(name: &str, object: &str) -> Undo {
    Undo::Custom {
        // `--no-sign`: with tag.gpgSign set, git would make a new signed tag (asking for a
        // message) instead of pointing the name at the object that was there.
        undo: git(&["tag", "--no-sign", "--", name, object]),
        redo: git(&["tag", "-d", "--", name]),
    }
}

/// Locking the worktree at `path`, or unlocking it when `locked`.
pub(super) fn toggle_worktree_lock(path: &str, locked: bool) -> Vec<Vec<String>> {
    let verb = if locked { "unlock" } else { "lock" };
    git(&["worktree", verb, path])
}

/// Removing the worktree at `path`; `force`: even with changes there, or locked.
pub(super) fn remove_worktree(path: &str, force: bool) -> Vec<Vec<String>> {
    if force {
        git(&["worktree", "remove", "--force", "--force", path])
    } else {
        git(&["worktree", "remove", path])
    }
}

/// Forgetting the worktrees whose folders are gone.
pub(super) fn prune_worktrees() -> Vec<Vec<String>> {
    git(&["worktree", "prune"])
}

/// Deleting the branch `short` on `remote`, only while it is at `target`, where it was last
/// fetched: commits pushed since are others'.
pub(super) fn delete_remote_branch(remote: &str, short: &str, target: &str) -> Vec<Vec<String>> {
    git(&[
        "push",
        &format!("--force-with-lease=refs/heads/{short}:{target}"),
        remote,
        "--delete",
        &format!("refs/heads/{short}"),
    ])
}

/// Fetching `remote`, pruning the remote branches gone there.
pub(super) fn fetch_remote(remote: &str) -> Vec<Vec<String>> {
    git(&["fetch", "--prune", remote])
}

/// Removing `remote`, with its remote branches.
pub(super) fn remove_remote(remote: &str) -> Vec<Vec<String>> {
    git(&["remote", "remove", remote])
}

#[cfg(test)]
#[path = "menu_plans_argv_tests.rs"]
mod argv_tests;
