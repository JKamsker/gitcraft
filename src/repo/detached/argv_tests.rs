//! The exact argv the branch keeping a detached HEAD's commits saves (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;
use crate::repo::ops;

/// The `EXPECT` marker, spelled out so the pins do not follow a change of the constant.
const EXPECT: &str = "\0expect";

#[test]
fn keeping_the_commits_on_a_branch_saves_the_same_argv() {
    let head = "0123456789abcdef0123456789abcdef01234567";
    let make: &[&str] = &["branch", "detached-0123456", head];
    assert_eq!(
        keep_steps("detached-0123456", head),
        (
            "Create branch detached-0123456".to_owned(),
            ops(&[make]),
            Undo::Custom {
                undo: ops(&[
                    &[EXPECT, "refs/heads/detached-0123456", head],
                    &["branch", "-D", "--", "detached-0123456"],
                ]),
                redo: ops(&[make]),
            },
        )
    );
    // A name that looks like a marker stays an operand.
    let (_, steps, undo) = keep_steps(EXPECT, "c1");
    assert_eq!(steps, ops(&[&["branch", EXPECT, "c1"]]));
    assert_eq!(
        undo,
        Undo::Custom {
            undo: ops(&[
                &[EXPECT, "refs/heads/\0expect", "c1"],
                &["branch", "-D", "--", EXPECT],
            ]),
            redo: ops(&[&["branch", EXPECT, "c1"]]),
        }
    );
}

/// Every step these plans save reads back as the step it was built as: the guard as the
/// expectation of the new branch at the commit, every other step as Git.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let (_, steps, undo) = keep_steps(EXPECT, "c1");
    assert_eq!(read_back(&steps), ["git"]);
    let read = |redo| read_back(&steps_of(&undo, redo));
    assert_eq!(read(false), ["expect-ref refs/heads/\0expect c1", "git"]);
    assert_eq!(read(true), ["git"]);
}

/// The undo steps of `undo` (its redo steps when `redo`).
fn steps_of(undo: &Undo, redo: bool) -> Vec<Vec<String>> {
    match (undo, redo) {
        (Undo::Custom { undo, .. }, false) => undo.clone(),
        (Undo::Custom { redo, .. }, true) => redo.clone(),
        _ => Vec::new(),
    }
}
