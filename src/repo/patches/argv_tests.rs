//! The exact argv applying a patch file saves, with its undo and redo (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;
use crate::repo::ops;

#[test]
fn applying_a_mail_saves_the_same_argv() {
    for file in ["/tmp/0001-fix.patch", "-x.patch", "\0expect"] {
        assert_eq!(
            apply_patch_steps(file, true),
            (
                ops(&[&["am", "--3way", file]]),
                Undo::HeadMove { mode: "--keep" }
            )
        );
    }
}

#[test]
fn applying_a_diff_saves_the_same_argv() {
    for file in ["/tmp/fix.diff", "-x.diff", "\0expect", "C:\\p ä.diff"] {
        assert_eq!(
            apply_patch_steps(file, false),
            (
                ops(&[&["apply", file]]),
                Undo::Custom {
                    undo: ops(&[&["apply", "-R", file]]),
                    redo: ops(&[&["apply", file]]),
                }
            )
        );
    }
}

/// Every step applying a patch, its undo and redo save reads back as Git, also with a patch path
/// that looks like a marker or an option: none is taken for an internal step.
#[test]
fn every_saved_step_reads_back_as_git() {
    use crate::repo::operations::is_expectation;
    let mut steps = Vec::new();
    for (file, mail) in [("-x.patch", true), ("\0expect", true), ("\0try", false)] {
        let (run, undo) = apply_patch_steps(file, mail);
        steps.extend(run);
        if let Undo::Custom { undo, redo } = undo {
            steps.extend(undo.into_iter().chain(redo));
        }
    }
    assert_eq!(steps.len(), 5);
    for step in &steps {
        let git = step.first().is_some_and(|word| !word.starts_with('\0'));
        assert!(git && !is_expectation(step), "{step:?}");
    }
}
