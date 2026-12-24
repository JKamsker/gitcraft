//! The exact argv each surgery plan saves (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

const MAIN: &str = "refs/heads/-main";
const ON_MAIN: [&str; 3] = ["\0expect-symref", "HEAD", MAIN];
const AT_HEAD: [&str; 3] = ["\0expect", "HEAD", "h1"];

#[test]
fn a_rebase_between_its_steps_saves_the_same_argv() {
    let command = ["-c", "sequence.editor=cp x", "rebase", "-i", "c1^"];
    let rebase = || ops(&[&command]).concat();
    assert_eq!(
        around(MAIN, "h1", Vec::new(), rebase(), unstack_moved()),
        ops(&[&ON_MAIN, &AT_HEAD, &command, &["reset", "--soft", "HEAD^"]])
    );
    let before = ops(&[&["update-ref", "refs/x", "x1"]]);
    let steps = around(MAIN, "h1", before, rebase(), Vec::new());
    assert_eq!(
        steps,
        ops(&[
            &ON_MAIN,
            &AT_HEAD,
            &["update-ref", "refs/x", "x1"],
            &command
        ])
    );
    assert_eq!(
        read_back(&steps),
        [
            "expect-symref HEAD refs/heads/-main",
            "expect-ref HEAD h1",
            "git",
            "git"
        ]
    );
}

#[test]
fn distributing_staged_fixes_saves_the_same_argv() {
    let steps = distribute_steps(MAIN, "h1", "t1", "n1");
    assert_eq!(
        steps,
        ops(&[
            &ON_MAIN,
            &AT_HEAD,
            &["diff", "--cached", "--quiet", "t1", "--"],
            &[
                "update-ref",
                "-m",
                "gitcraft: distribute staged fixes",
                "HEAD",
                "n1",
                "h1"
            ],
        ])
    );
    assert_eq!(read_back(&steps)[2..], ["git", "git"]);
    assert_eq!(
        git_absorb_steps("", "h1"),
        ops(&[
            &["\0expect-symref", "HEAD", ""],
            &AT_HEAD,
            &["-c", "sequence.editor=true", "absorb", "--and-rebase"],
        ])
    );
}
