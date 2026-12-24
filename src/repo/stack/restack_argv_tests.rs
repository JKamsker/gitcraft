//! The exact argv the undo and redo of a restack, and a stack's own config changes, save (#193),
//! taken from the producers before they built typed steps.
use super::restack::undo_steps;
use super::stack::restack::{Moved, Place};
use super::stack::{Recorded, restore_ops, set_parent_ops, unset_parent_ops};
use crate::repo::operations::read_back;
use crate::repo::ops;

fn moved(branch: &str, base_before: Option<&str>, place: Place) -> Moved {
    Moved {
        branch: branch.to_owned(),
        before: format!("{branch}0"),
        after: format!("{branch}1"),
        base_before: base_before.map(str::to_owned),
        base_after: format!("{branch}-base"),
        place,
    }
}

const SET: [&str; 3] = ["config", "--local", "--replace-all"];
const UNSET: [&str; 3] = ["config", "--local", "--unset-all"];

#[test]
fn undoing_and_redoing_a_restack_save_the_same_argv() {
    let list = [
        moved("n", None, Place::Nowhere),
        moved("w", Some("w-old"), Place::Worktree("/w t".into())),
        moved("h", Some(""), Place::Here),
    ];
    let (undo, redo) = undo_steps(&list);
    let base = |branch: &str| format!("branch.{branch}.gitcraft-parent-base");
    let (n, w, h) = (base("n"), base("w"), base("h"));
    let set = |key, value| [&SET[..], &[key, value]].concat();
    let unset = |key| [&UNSET[..], &[key]].concat();
    let guards = |at: [&str; 3]| {
        ops(&[
            &["\0expect", "refs/heads/n", at[0]],
            &["\0expect", "refs/heads/w", at[1]],
            &["\0expect-symref", "HEAD", "refs/heads/w", "/w t"],
            &["\0expect", "refs/heads/h", at[2]],
            &["\0expect-symref", "HEAD", "refs/heads/h"],
        ])
    };
    let back = ops(&[
        &["reset", "-q", "--keep", "h0"],
        &set(&h, ""),
        &unset(&h),
        &["-C", "/w t", "reset", "-q", "--keep", "w0"],
        &set(&w, "w-old"),
        &["branch", "-f", "--", "n", "n0"],
        &set(&n, ""),
        &unset(&n),
    ]);
    assert_eq!(undo, [guards(["n1", "w1", "h1"]), back].concat());
    let again = ops(&[
        &["reset", "-q", "--keep", "h1"],
        &set(&h, "h-base"),
        &["-C", "/w t", "reset", "-q", "--keep", "w1"],
        &set(&w, "w-base"),
        &["branch", "-f", "--", "n", "n1"],
        &set(&n, "n-base"),
    ]);
    assert_eq!(redo, [guards(["n0", "w0", "h0"]), again].concat());
    let read = read_back(&undo);
    assert!(
        read[2].contains("Symref") && read[2].contains("/w t"),
        "{read:?}"
    );
    assert!(read[5..].iter().all(|step| step == "git"), "{read:?}");
}

#[test]
fn a_stacks_config_changes_save_the_same_argv() {
    let (parent, base) = ("branch.x.gitcraft-parent", "branch.x.gitcraft-parent-base");
    let set = |key, value| [&SET[..], &[key, value]].concat();
    let unset = |key| [&UNSET[..], &[key]].concat();
    assert_eq!(
        set_parent_ops("x", "main", "b1"),
        ops(&[&set(parent, "main"), &set(base, "b1")])
    );
    let gone = ops(&[
        &set(parent, ""),
        &unset(parent),
        &set(base, ""),
        &unset(base),
    ]);
    assert_eq!(unset_parent_ops("x"), gone);
    assert_eq!(restore_ops("x", None), gone);
    let recorded = |base: Option<&str>| Recorded {
        parent: "p".to_owned(),
        base: base.map(str::to_owned),
    };
    assert_eq!(
        restore_ops("x", Some(&recorded(Some("b0")))),
        ops(&[&set(parent, "p"), &set(base, "b0")])
    );
    assert_eq!(
        restore_ops("x", Some(&recorded(None))),
        ops(&[&set(parent, "p"), &set(base, ""), &unset(base)])
    );
}
