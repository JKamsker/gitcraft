//! The exact argv the empty first commit, its undo and its redo save (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;
use crate::repo::ops;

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

/// Every step the empty first commit, its undo and redo save reads back as the step it was built
/// as: the guards as what they expect, the commit and the delete as Git.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() -> Result<(), String> {
    use crate::repo::operations::{expected_ref, expected_symref, is_expectation};
    let branch = "refs/heads/\0expect";
    let (commit, undo) = empty_commit_steps(branch);
    let Undo::Custom { undo, redo } = undo else {
        return Err("the empty first commit is undone by its own steps".into());
    };
    let mut read = Vec::new();
    for step in [commit, undo, redo].iter().flatten() {
        if let Some((name, tip)) = expected_ref(step) {
            read.push(format!("{name}@{tip}"));
        } else if let Some((name, target, None)) = expected_symref(step) {
            read.push(format!("{name}->{target}"));
        } else {
            let git = step.first().is_some_and(|word| !word.starts_with('\0'));
            assert!(git && !is_expectation(step), "{step:?}");
            read.push("git".to_owned());
        }
    }
    let commit = ["HEAD@", "HEAD->refs/heads/\0expect", "git"];
    let undo = ["HEAD->refs/heads/\0expect", "refs/heads/\0expect@", "git"];
    assert_eq!(read, [&commit[..], &undo, &commit].concat());
    Ok(())
}
