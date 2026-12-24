//! The exact argv each stash plan saves (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

#[test]
fn popping_dropping_and_storing_save_the_same_argv() {
    let newest: &[&str] = &["\0expect", "refs/stash", ""];
    assert_eq!(pop_undo(), ops(&[newest, &["stash", "pop", "--index"]]));
    assert_eq!(drop_undo(), ops(&[newest, &["stash", "drop", "-q"]]));
    assert_eq!(
        store_steps("On main: ünï", "s1"),
        ops(&[&["stash", "store", "-m", "On main: ünï", "s1"]])
    );
}

/// It runs, and is redone, as exactly the arguments the dialog made.
#[test]
fn pushing_a_stash_saves_the_same_argv() {
    let push = ["stash", "push", "-u", "-m", "ünï", "--", ":(literal)-x"];
    let steps = push_steps(&push.map(str::to_owned));
    assert_eq!(steps, ops(&[&push]));
    assert_eq!(read_back(&steps), ["git"]);
}

/// Only the checks of the undo it replaces are kept: the guard's learnt commit, not the pop.
#[test]
fn putting_staged_changes_back_saves_the_same_argv() {
    let popped = ops(&[
        &["\0expect", "refs/stash", "s1"],
        &["stash", "pop", "--index"],
    ]);
    let steps = reapply_undo(&popped, ("b1", "t1"), "/p a/x.patch");
    let nowarn = "--whitespace=nowarn";
    assert_eq!(
        steps,
        ops(&[
            &["\0expect", "refs/stash", "s1"],
            &["\0expect-tree", "stash@{0}^1", "b1"],
            &["\0expect-tree", "stash@{0}^2", "t1"],
            &["apply", "--check", nowarn, "/p a/x.patch"],
            &["apply", "--cached", "--check", nowarn, "/p a/x.patch"],
            &["apply", nowarn, "/p a/x.patch"],
            &["apply", "--cached", nowarn, "/p a/x.patch"],
            &["stash", "drop", "-q"],
        ])
    );
    let read = read_back(&steps);
    assert_eq!(read[0], "expect-ref refs/stash s1");
    assert!(
        read[1..3].iter().all(|step| step.contains("Tree")),
        "{read:?}"
    );
    assert!(read[3..].iter().all(|step| step == "git"), "{read:?}");
}
