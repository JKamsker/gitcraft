//! The exact argv each tag, worktree and remote menu plan saves (#193). The expectations were
//! taken from the producers before they built typed steps, so building them typed changes no
//! byte of a plan.
use super::*;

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
