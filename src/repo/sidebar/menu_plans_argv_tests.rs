//! The exact argv each tag, worktree and remote menu plan saves (#193). The expectations were
//! taken from the producers before they built typed steps, so building them typed changes no
//! byte of a plan.
use super::*;
use crate::repo::ops;

/// The `EXPECT` marker, spelled out so the pins show a marker-like operand stays an operand.
const EXPECT: &str = "\0expect";

#[test]
fn pushing_and_deleting_a_remote_tag_saves_the_same_argv() {
    assert_eq!(
        push_tag("origin", "v1"),
        ops(&[&["push", "origin", "refs/tags/v1"]])
    );
    assert_eq!(
        delete_remote_tag("up stream", "-v"),
        ops(&[&["push", "up stream", "--delete", "refs/tags/-v"]])
    );
}

#[test]
fn deleting_a_tag_and_its_undo_save_the_same_argv() {
    assert_eq!(
        delete_tag("v1", Some("t1")),
        ops(&[&["update-ref", "-d", "refs/tags/v1", "t1"]])
    );
    assert_eq!(delete_tag("-v", None), ops(&[&["tag", "-d", "--", "-v"]]));
    assert_eq!(
        delete_tag_undo(EXPECT, "t1"),
        Undo::Custom {
            undo: ops(&[&["tag", "--no-sign", "--", EXPECT, "t1"]]),
            redo: ops(&[&["tag", "-d", "--", EXPECT]]),
        }
    );
}

#[test]
fn worktree_menu_plans_save_the_same_argv() {
    let path = "/repo/wt ü";
    assert_eq!(
        toggle_worktree_lock(path, false),
        ops(&[&["worktree", "lock", path]])
    );
    assert_eq!(
        toggle_worktree_lock(path, true),
        ops(&[&["worktree", "unlock", path]])
    );
    assert_eq!(
        remove_worktree(path, false),
        ops(&[&["worktree", "remove", path]])
    );
    assert_eq!(
        remove_worktree(path, true),
        ops(&[&["worktree", "remove", "--force", "--force", path]])
    );
    assert_eq!(prune_worktrees(), ops(&[&["worktree", "prune"]]));
}

#[test]
fn remote_menu_plans_save_the_same_argv() {
    assert_eq!(
        delete_remote_branch("origin", "feat/x", "c1"),
        ops(&[&[
            "push",
            "--force-with-lease=refs/heads/feat/x:c1",
            "origin",
            "--delete",
            "refs/heads/feat/x",
        ]])
    );
    assert_eq!(
        fetch_remote("origin"),
        ops(&[&["fetch", "--prune", "origin"]])
    );
    assert_eq!(remove_remote(EXPECT), ops(&[&["remote", "remove", EXPECT]]));
}

/// Every step these plans save reads back as the Git step it was built as, also with names
/// that look like options or markers.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let Undo::Custom { undo, redo } = delete_tag_undo(EXPECT, "t1") else {
        unreachable!("deleting a tag is undone with its own steps");
    };
    for steps in [
        push_tag(EXPECT, "-v"),
        delete_remote_tag(EXPECT, "-v"),
        delete_tag(EXPECT, Some("t1")),
        delete_tag(EXPECT, None),
        undo,
        redo,
        toggle_worktree_lock(EXPECT, true),
        toggle_worktree_lock(EXPECT, false),
        remove_worktree(EXPECT, true),
        remove_worktree(EXPECT, false),
        prune_worktrees(),
        delete_remote_branch(EXPECT, "-x", "c1"),
        fetch_remote(EXPECT),
        remove_remote(EXPECT),
    ] {
        assert_eq!(read_back(&steps), ["git"], "{steps:?}");
    }
}
