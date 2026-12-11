//! The exact argv the undo and redo of a cleanly reverted piece save (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;
use crate::repo::ops;

#[test]
fn undoing_a_cleanly_reverted_piece_saves_the_same_argv() {
    for file in [
        "/tmp/gitcraft-patch-1.diff",
        "-x.diff",
        "\0expect",
        "C:\\p ä.diff",
    ] {
        assert_eq!(
            clean_revert_undo(file),
            Undo::Custom {
                undo: ops(&[&["apply", "--whitespace=nowarn", file]]),
                redo: ops(&[&["apply", "--reverse", "--whitespace=nowarn", file]]),
            }
        );
    }
}

/// Every step the undo and redo of a reverted piece save reads back as Git, also with a patch
/// path that looks like a marker or an option: none is taken for an internal step.
#[test]
fn every_saved_step_reads_back_as_git() -> Result<(), String> {
    use crate::repo::operations::is_expectation;
    for file in ["-x.diff", "\0expect"] {
        let Undo::Custom { undo, redo } = clean_revert_undo(file) else {
            return Err("a reverted piece is undone by its own steps".into());
        };
        for step in undo.iter().chain(&redo) {
            let git = step.first().is_some_and(|word| !word.starts_with('\0'));
            assert!(git && !is_expectation(step), "{step:?}");
        }
    }
    Ok(())
}
