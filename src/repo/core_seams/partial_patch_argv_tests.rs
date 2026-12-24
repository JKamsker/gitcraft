//! The exact argv applying picked lines saves (#193), taken from the producer before it built
//! typed steps.
use super::*;
use crate::repo::ops;

#[test]
fn applying_picked_lines_saves_the_same_argv() {
    for (pick, args) in [
        (diff::Pick::Stage, &["apply", "--cached", "/p a"][..]),
        (
            diff::Pick::Unstage,
            &["apply", "--cached", "--reverse", "/p a"],
        ),
        (diff::Pick::Discard, &["apply", "--reverse", "/p a"]),
        (diff::Pick::Revert, &["apply", "--reverse", "/p a"]),
    ] {
        let (steps, undo) = picked_patch_steps(pick, "/p a");
        assert_eq!(steps, ops(&[args]), "{pick:?}");
        let expected = if pick == diff::Pick::Discard {
            Undo::Custom {
                undo: ops(&[&["apply", "/p a"]]),
                redo: steps,
            }
        } else {
            Undo::None
        };
        assert_eq!(undo, expected, "{pick:?}");
    }
}
