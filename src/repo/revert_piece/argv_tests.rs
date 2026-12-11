//! The exact argv the undo and redo of a cleanly reverted piece save (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;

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
