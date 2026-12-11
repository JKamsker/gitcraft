//! The exact argv each branch action saves (#193). The expectations were taken from the
//! producers before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::git::InProgress;
use crate::repo::ops;

const KEEP: Undo = Undo::HeadMove { mode: "--keep" };

/// What an undoable action runs, and how it is undone.
fn undoable(action: Action) -> Option<(String, Vec<Vec<String>>, Undo)> {
    match action {
        Action::UndoableOps {
            label, ops, undo, ..
        } => Some((label, ops, undo)),
        _ => None,
    }
}

/// What a confirmation runs once confirmed, and its alternative (label, steps).
type Confirmed = (Vec<Vec<String>>, Option<(String, Vec<Vec<String>>)>);

/// What a confirmation runs once confirmed, and its alternative.
fn confirmed(action: Action) -> Option<Confirmed> {
    match action {
        Action::Dialog(Dialog::Confirm {
            ops, alternative, ..
        }) => Some((ops, alternative)),
        _ => None,
    }
}

#[test]
fn merging_a_branch_saves_the_same_argv() {
    let message = "Merge branch 'feat' into work";
    assert_eq!(
        undoable(merge_action(BranchRef::local("feat"), "work")),
        Some((
            "Merge feat into work".to_owned(),
            ops(&[&["merge", "--no-edit", "-m", message, "refs/heads/feat"]]),
            KEEP,
        ))
    );
    // A remote-tracking branch is named in full, and into `main` says no `into`.
    assert_eq!(
        undoable(merge_action(BranchRef::remote("origin/-x"), "main")),
        Some((
            "Merge origin/-x into main".to_owned(),
            ops(&[&[
                "merge",
                "--no-edit",
                "-m",
                "Merge remote-tracking branch 'origin/-x'",
                "refs/remotes/origin/-x",
            ]]),
            KEEP,
        ))
    );
}

#[test]
fn fast_forwarding_saves_the_same_argv() {
    assert_eq!(
        undoable(fast_forward_action(
            BranchRef::remote("origin/main"),
            "main"
        )),
        Some((
            "Fast-forward main to origin/main".to_owned(),
            ops(&[&["merge", "--ff-only", "refs/remotes/origin/main"]]),
            KEEP,
        ))
    );
}

#[test]
fn cherry_picking_a_commit_saves_the_same_argv() {
    let hash = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(
        undoable(cherry_pick_action(hash)),
        Some((
            "Cherry-pick 01234567".to_owned(),
            ops(&[&["cherry-pick", hash]]),
            KEEP,
        ))
    );
}

#[test]
fn aborting_what_is_in_progress_saves_the_same_argv() {
    let cases = [
        (InProgress::Merge, "merge"),
        (InProgress::CherryPick, "cherry-pick"),
        (InProgress::Revert, "revert"),
        (InProgress::Rebase, "rebase"),
        (InProgress::Am, "am"),
    ];
    for (state, command) in cases {
        assert_eq!(
            confirmed(abort_action(state)),
            Some((ops(&[&[command, "--abort"]]), None)),
            "{command}"
        );
    }
}

/// Every step these actions save reads back as the Git step it was built as, also with a
/// branch or a commit named like an option or a marker.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let ran = |action: Action| undoable(action).map(|(_, ops, _)| read_back(&ops));
    let git = Some(vec!["git".to_owned()]);
    assert_eq!(ran(merge_action(BranchRef::local("\0expect"), "-x")), git);
    assert_eq!(
        ran(fast_forward_action(BranchRef::remote("-x"), "main")),
        git
    );
    assert_eq!(ran(cherry_pick_action("\0expect")), git);
    let aborted = confirmed(abort_action(InProgress::Rebase)).map(|(ops, _)| read_back(&ops));
    assert_eq!(aborted, git);
}
