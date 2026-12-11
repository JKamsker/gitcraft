//! The exact argv the reflog view's cherry-pick and stash apply save (#193). The expectations
//! were taken from the producers before they built typed steps, so building them typed changes
//! no byte of a plan.
use super::*;
use crate::repo::ops;

fn pick(hash: &str, stash: bool) -> Pick {
    Pick {
        hash: hash.to_owned(),
        summary: "s".to_owned(),
        merge: false,
        stash,
    }
}

/// An action's label, what it runs, and how it is undone (`None`: it is not undoable).
fn planned(action: Action) -> Option<(String, Vec<Vec<String>>, Option<Undo>)> {
    match action {
        Action::UndoableOps {
            label, ops, undo, ..
        } => Some((label, ops, Some(undo))),
        Action::Ops { label, ops, .. } => Some((label, ops, None)),
        _ => None,
    }
}

#[test]
fn cherry_picking_a_reflog_commit_saves_the_same_argv() {
    let hash = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(
        planned(cherry_pick(&pick(hash, false))),
        Some((
            "Cherry-pick 01234567".to_owned(),
            ops(&[&["cherry-pick", hash]]),
            Some(Undo::HeadMove { mode: "--keep" }),
        ))
    );
}

#[test]
fn applying_a_dropped_stash_saves_the_same_argv() {
    let hash = "fedcba9876543210fedcba9876543210fedcba98";
    assert_eq!(
        planned(apply_stash(&pick(hash, true))),
        Some((
            "Apply stash fedcba98".to_owned(),
            ops(&[&["stash", "apply", "--index", hash]]),
            None,
        ))
    );
}

/// Every step these actions save reads back as the Git step it was built as.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    for action in [
        cherry_pick(&pick("\0expect", false)),
        apply_stash(&pick("-x", true)),
    ] {
        let steps = planned(action).map(|(_, ops, _)| read_back(&ops));
        assert_eq!(steps, Some(vec!["git".to_owned()]));
    }
}
