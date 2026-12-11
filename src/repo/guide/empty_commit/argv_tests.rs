//! The exact argv the empty first commit, its undo and its redo save (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;

/// The markers, spelled out so the pins do not follow a change of the constants.
const EXPECT: &str = "\0expect";
const EXPECT_SYMREF: &str = "\0expect-symref";

#[test]
fn the_empty_first_commit_saves_the_same_argv() {
    let commit = ops(&[
        &[EXPECT, "HEAD", ""],
        &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
        &["commit", "--allow-empty", "-m", "Initial commit"],
    ]);
    let undo = ops(&[
        &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
        &[EXPECT, "refs/heads/main", ""],
        &["update-ref", "-d", "refs/heads/main"],
    ]);
    assert_eq!(
        empty_commit_steps("refs/heads/main"),
        (commit.clone(), Undo::Custom { undo, redo: commit })
    );
}

#[test]
fn the_empty_first_commit_on_an_unusual_branch_name_saves_the_same_argv() {
    // A name that looks like an option or a marker stays an operand.
    let branch = "refs/heads/-mä\0expect";
    let commit = ops(&[
        &[EXPECT, "HEAD", ""],
        &[EXPECT_SYMREF, "HEAD", branch],
        &["commit", "--allow-empty", "-m", "Initial commit"],
    ]);
    let undo = ops(&[
        &[EXPECT_SYMREF, "HEAD", branch],
        &[EXPECT, branch, ""],
        &["update-ref", "-d", branch],
    ]);
    assert_eq!(
        empty_commit_steps(branch),
        (commit.clone(), Undo::Custom { undo, redo: commit })
    );
}
