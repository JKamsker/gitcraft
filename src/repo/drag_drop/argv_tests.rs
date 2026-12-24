//! The exact argv the drops save (#193), taken from the producers before they built typed steps.
use super::{Action, Offer, Rev};
use crate::repo::operations::read_back;
use crate::repo::{Undo, ops};

fn saved(offer: &Offer) -> (Vec<Vec<String>>, Undo) {
    match offer.action() {
        Action::UndoableOps { ops, undo, .. } => (ops, undo),
        _ => (Vec::new(), Undo::None),
    }
}

fn branch(name: &str, remote: bool) -> Rev {
    Rev::Branch {
        name: name.to_owned(),
        remote,
    }
}

fn commit(hash: &str) -> Rev {
    Rev::Commit {
        hash: hash.to_owned(),
    }
}

#[test]
fn a_fast_forward_of_another_branch_saves_the_same_argv() {
    let (steps, undo) = saved(&Offer::FastForward {
        branch: "x".into(),
        to: branch("main", false),
        to_tip: "b2".into(),
        from_tip: "a1".into(),
        checked_out: false,
    });
    let force = |at| ["branch", "-f", "--end-of-options", "x", at];
    let run = ops(&[&["\0expect", "refs/heads/x", "a1"], &force("b2")]);
    assert_eq!(steps, run);
    assert_eq!(read_back(&steps), ["expect-ref refs/heads/x a1", "git"]);
    assert_eq!(
        undo,
        Undo::Custom {
            undo: ops(&[&["\0expect", "refs/heads/x", ""], &force("a1")]),
            redo: run,
        }
    );
}

#[test]
fn drops_on_what_is_checked_out_save_the_same_argv() {
    let on_x: &[&str] = &["\0expect-symref", "HEAD", "refs/heads/x"];
    let keep = Undo::HeadMove { mode: "--keep" };
    let merge = |from| Offer::Merge {
        from,
        into: "x".into(),
    };
    assert_eq!(
        saved(&merge(commit("abc"))),
        (ops(&[on_x, &["merge", "--no-edit", "abc"]]), keep.clone())
    );
    let (steps, _) = saved(&merge(branch("origin/y", true)));
    assert_eq!(
        read_back(&steps),
        ["expect-symref HEAD refs/heads/x", "git"]
    );
    assert_eq!(
        saved(&Offer::Rebase {
            branch: "x".into(),
            onto: commit("abc"),
        }),
        (ops(&[on_x, &["rebase", "abc"]]), keep)
    );
    let (detached, _) = saved(&Offer::Merge {
        from: commit("abc"),
        into: "HEAD".into(),
    });
    assert_eq!(detached[0], ["\0expect-symref", "HEAD", ""]);
}
