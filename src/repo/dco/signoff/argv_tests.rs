//! The exact argv each sign-off plan saves (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

const LOCAL: &str = "refs/heads/-x";
const SYMREF: [&str; 3] = ["\0expect-symref", "HEAD", LOCAL];

fn plan(push: bool, tracking: bool) -> Plan {
    let tracking = tracking.then(|| "refs/remotes/o/y".to_owned());
    Plan {
        branch: "-x".to_owned(),
        head: "h1".to_owned(),
        base: "b1".to_owned(),
        commits: Vec::new(),
        push: push.then(|| PushTarget {
            remote: "o".to_owned(),
            urls: Vec::new(),
            remote_ref: "refs/heads/y".to_owned(),
            seen: tracking.is_some().then(|| "s1".to_owned()),
            tracking,
        }),
    }
}

#[test]
fn signing_off_saves_the_same_argv() {
    let sign = [
        "-c",
        "rebase.updateRefs=false",
        "rebase",
        "--signoff",
        "--force-rebase",
        "b1",
    ];
    let local = ops(&[&SYMREF, &["\0expect", LOCAL, "h1"], &sign]);
    let push = |lease: &str| ops(&[&["push", lease, "--", "o", "refs/heads/-x:refs/heads/y"]]);
    assert_eq!(plan(false, false).steps(), local);
    let seen = push("--force-with-lease=refs/heads/y:s1");
    assert_eq!(plan(true, true).push_steps(), seen);
    assert_eq!(
        plan(true, true).steps(),
        [local.clone(), seen.clone()].concat()
    );
    assert_eq!(
        plan(true, false).steps(),
        [local, push("--force-with-lease=refs/heads/y:")].concat()
    );
    assert_eq!(
        read_back(&plan(true, true).steps()),
        [
            "expect-symref HEAD refs/heads/-x",
            "expect-ref refs/heads/-x h1",
            "git",
            "git"
        ]
    );
    assert_eq!(
        plan(true, true).redo_steps(),
        [
            ops(&[&SYMREF, &["\0expect", LOCAL, ""], &sign]),
            push("--force-with-lease=refs/heads/y")
        ]
        .concat()
    );
}

#[test]
fn undoing_a_sign_off_saves_the_same_argv() {
    let reset: &[&str] = &["reset", "--keep", "h1"];
    let back = |lease: &'static str| ["push", lease, "--", "o", "h1:refs/heads/y"];
    let learnt: &[&str] = &["\0expect", LOCAL, ""];
    assert_eq!(
        plan(true, true).undo_steps(),
        ops(&[
            &SYMREF,
            learnt,
            &["\0expect", "refs/remotes/o/y", ""],
            &back("--force-with-lease=refs/heads/y"),
            reset
        ])
    );
    assert_eq!(
        plan(true, false).undo_steps(),
        ops(&[
            &SYMREF,
            learnt,
            &back("--force-with-lease=refs/heads/y:"),
            reset
        ])
    );
    assert_eq!(
        plan(false, false).local_undo("n1"),
        (
            ops(&[&SYMREF, &["\0expect", LOCAL, "n1"], reset]),
            ops(&[
                &SYMREF,
                &["\0expect", LOCAL, "h1"],
                &["reset", "--keep", "n1"]
            ])
        )
    );
}
