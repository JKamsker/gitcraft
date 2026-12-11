//! The exact argv applying a patch file saves, with its undo and redo (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;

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
