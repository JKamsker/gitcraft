//! The exact argv the stash menu saves (#193), taken from the producer before it built typed
//! steps.
use super::{StashOp, stash_ops};
use crate::git::Stash;
use crate::repo::ops;

#[test]
fn the_stash_menu_saves_the_same_argv() {
    let stash = |name: &str, hash: &str| Stash {
        name: name.to_owned(),
        hash: hash.to_owned(),
        base: String::new(),
        message: String::new(),
        author: String::new(),
        email: String::new(),
        time: 0,
        date: String::new(),
    };
    let (seen, by_name) = (stash("stash@{1}", "abc"), stash("stash@{1}", ""));
    let pop = ["stash", "pop", "--index", "stash@{1}"];
    let drop = ["stash", "drop", "stash@{1}"];
    let same: [&[&str]; 2] = [
        &["merge-base", "--is-ancestor", "stash@{1}", "abc"],
        &["merge-base", "--is-ancestor", "abc", "stash@{1}"],
    ];
    for (op, step) in [(StashOp::Pop, &pop[..]), (StashOp::Drop, &drop[..])] {
        assert_eq!(stash_ops(&seen, op), ops(&[same[0], same[1], step]));
        assert_eq!(stash_ops(&by_name, op), ops(&[step]));
    }
    for (stash, target) in [(seen, "abc"), (by_name, "stash@{1}")] {
        assert_eq!(
            stash_ops(&stash, StashOp::Apply),
            ops(&[&["stash", "apply", "--index", target]])
        );
    }
}
