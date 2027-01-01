//! The exact argv the timeline's plans save (#193): a branch made at an old tip, the branch a
//! removal plays later work on, and a jump putting the branches and HEAD back. The expectations
//! were taken from the producers before they built typed steps, so building them typed changes
//! no byte of a plan.
use std::collections::BTreeMap;

use super::super::RefState;
use super::super::snapshot::restore_steps;
use super::*;
use crate::repo::ops;

/// The markers, spelled out so the pins do not follow a change of the constants.
const EXPECT: &str = "\0expect";
const EXPECT_SYMREF: &str = "\0expect-symref";
const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccc";
const WHY: &str = "gitcraft: undo tree";

fn state(branch: &str, head: &str, branches: &[(&str, &str)]) -> RefState {
    RefState {
        branch: branch.to_owned(),
        head: head.to_owned(),
        branches: branches
            .iter()
            .map(|(n, c)| ((*n).to_owned(), (*c).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn a_branch_at_an_old_tip_saves_the_same_argv() {
    let make: &[&str] = &["branch", "main-was-aaaaaaaa", A];
    assert_eq!(
        branch_at("main-was-aaaaaaaa", A),
        (
            ops(&[make]),
            Undo::Custom {
                undo: ops(&[
                    &[EXPECT, "refs/heads/main-was-aaaaaaaa", A],
                    &["branch", "-D", "--", "main-was-aaaaaaaa"],
                ]),
                redo: ops(&[make]),
            }
        )
    );
}

#[test]
fn the_branch_a_removal_made_saves_the_same_undo_and_redo() {
    assert_eq!(
        replayed_branch_undo("-x", A),
        (
            ops(&[&[EXPECT, "refs/heads/-x", A], &["branch", "-D", "--", "-x"]]),
            ops(&[&["branch", "--", "-x", A]]),
        )
    );
}

#[test]
fn a_jump_on_the_branch_checked_out_saves_the_same_argv() {
    // main moves back, feat goes, gone comes back: checks first, the others, then main in place.
    let now = state("main", B, &[("main", B), ("feat", C)]);
    let target = state("main", A, &[("main", A), ("gone", C)]);
    assert_eq!(
        restore_steps(&now, &target, &[]),
        Ok(ops(&[
            &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
            &[EXPECT, "refs/heads/feat", C],
            &[EXPECT, "refs/heads/gone", ""],
            &[EXPECT, "refs/heads/main", B],
            &["update-ref", "-m", WHY, "-d", "refs/heads/feat", C],
            &["update-ref", "-m", WHY, "refs/heads/gone", C, ""],
            &["reset", "--keep", A],
        ]))
    );
}

#[test]
fn a_jump_to_another_branch_or_a_detached_head_saves_the_same_argv() {
    let now = state("main", B, &[("main", B), ("feat", C)]);
    // To a branch not there now: made first, checked out, then the one checked out moves.
    let target = state("new", A, &[("main", A), ("feat", C), ("new", A)]);
    assert_eq!(
        restore_steps(&now, &target, &[]),
        Ok(ops(&[
            &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
            &[EXPECT, "refs/heads/main", B],
            &[EXPECT, "refs/heads/new", ""],
            &["update-ref", "-m", WHY, "refs/heads/new", A, ""],
            &["checkout", "--no-overwrite-ignore", "new", "--"],
            &["update-ref", "-m", WHY, "refs/heads/main", A, B],
        ]))
    );
    // From a detached HEAD to one elsewhere: HEAD is checked to be detached and where it was.
    let now = state("", C, &[("main", B)]);
    let target = state("", A, &[("main", B)]);
    assert_eq!(
        restore_steps(&now, &target, &[]),
        Ok(ops(&[
            &[EXPECT_SYMREF, "HEAD", ""],
            &[EXPECT, "HEAD", C],
            &["checkout", "--no-overwrite-ignore", "--detach", A, "--"],
        ]))
    );
}

/// Every step these plans save reads back as the step it was built as: the checks as the
/// expectations of HEAD and of each branch where it was read, every other step as Git.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let (steps, undo) = branch_at("-x", A);
    assert_eq!(read_back(&steps), ["git"]);
    let Undo::Custom { undo, redo } = undo else {
        unreachable!("a branch at an old tip is undone with its own steps");
    };
    assert_eq!(
        read_back(&undo),
        [format!("expect-ref refs/heads/-x {A}"), "git".to_owned()]
    );
    assert_eq!(read_back(&redo), ["git"]);
    let (undo, redo) = replayed_branch_undo("-x", A);
    assert_eq!(
        read_back(&undo),
        [format!("expect-ref refs/heads/-x {A}"), "git".to_owned()]
    );
    assert_eq!(read_back(&redo), ["git"]);
    let now = state("main", B, &[("main", B), ("feat", C)]);
    let target = state("main", A, &[("main", A), ("gone", C)]);
    let jump = restore_steps(&now, &target, &[]).unwrap_or_default();
    assert_eq!(
        read_back(&jump),
        [
            "expect-symref HEAD refs/heads/main".to_owned(),
            format!("expect-ref refs/heads/feat {C}"),
            "expect-ref refs/heads/gone ".to_owned(),
            format!("expect-ref refs/heads/main {B}"),
            "git".to_owned(),
            "git".to_owned(),
            "git".to_owned(),
        ]
    );
    let detached = restore_steps(&state("", C, &[]), &state("", A, &[]), &[]).unwrap_or_default();
    assert_eq!(
        read_back(&detached),
        [
            "expect-symref HEAD ".to_owned(),
            format!("expect-ref HEAD {C}"),
            "git".to_owned(),
        ]
    );
}
