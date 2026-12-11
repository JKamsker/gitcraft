//! The exact argv the branch keeping a detached HEAD's commits saves (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;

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
