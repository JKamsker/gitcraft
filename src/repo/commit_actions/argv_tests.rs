//! The exact argv cherry-picking, reverting and resetting to a commit save (#193). The
//! expectations were taken from the producers before they built typed steps, so building them
//! typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

/// The markers, spelled out so the pins do not follow a change of the constants.
const EXPECT: &str = "\0expect";
const EXPECT_SYMREF: &str = "\0expect-symref";

/// What an undoable action runs, and how it is undone.
type Undoable = (String, Vec<Vec<String>>, Refresh, Undo);

fn undoable(action: Action) -> Result<Undoable, String> {
    match action {
        Action::UndoableOps {
            label,
            ops,
            refresh,
            undo,
        } => Ok((label, ops, refresh, undo)),
        _ => Err("an undoable operation expected".into()),
    }
}

#[test]
fn cherry_picking_a_commit_saves_the_same_argv() -> Result<(), String> {
    assert_eq!(
        undoable(cherry_pick_action("c1", "c1s"))?,
        (
            "Cherry-pick c1s".to_owned(),
            ops(&[&["cherry-pick", "c1"]]),
            Refresh::All,
            Undo::HeadMove { mode: "--keep" },
        )
    );
    // A hash that looks like an option or a marker stays the one operand.
    let marked = undoable(cherry_pick_action(EXPECT, "x"))?.1;
    assert_eq!(marked, ops(&[&["cherry-pick", EXPECT]]));
    Ok(())
}

#[test]
fn reverting_a_commit_saves_the_same_argv() -> Result<(), String> {
    assert_eq!(
        undoable(revert_action("c1", "c1s"))?,
        (
            "Revert c1s".to_owned(),
            ops(&[&["revert", "--no-edit", "c1"]]),
            Refresh::All,
            Undo::HeadMove { mode: "--keep" },
        )
    );
    let marked = undoable(revert_action("-x", "x"))?.1;
    assert_eq!(marked, ops(&[&["revert", "--no-edit", "-x"]]));
    Ok(())
}

#[test]
fn resetting_a_branch_saves_the_same_argv() {
    for mode in ["--soft", "--mixed", "--keep", "--hard"] {
        assert_eq!(
            reset_steps(mode, "c1", "main", "h1"),
            ops(&[
                &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
                &[EXPECT, "HEAD", "h1"],
                &["reset", mode, "c1"],
            ])
        );
    }
    assert_eq!(
        reset_steps("--keep", EXPECT, "feat/日本", ""),
        ops(&[
            &[EXPECT_SYMREF, "HEAD", "refs/heads/feat/日本"],
            &[EXPECT, "HEAD", ""],
            &["reset", "--keep", EXPECT],
        ])
    );
}

#[test]
fn resetting_a_detached_head_saves_the_same_argv() {
    // Detached: the symref guard expects no branch checked out.
    assert_eq!(
        reset_steps("--hard", "c1", "HEAD", "h1"),
        ops(&[
            &[EXPECT_SYMREF, "HEAD", ""],
            &[EXPECT, "HEAD", "h1"],
            &["reset", "--hard", "c1"],
        ])
    );
}

#[test]
fn every_reset_mode_asks_with_the_same_argv_and_undo() -> Result<(), String> {
    let r = Rewrite {
        hash: "c1",
        short: "c1s",
        summary: "subject",
        target: "main",
        head: "h1",
    };
    let modes = [
        ("--soft", "--soft"),
        ("--mixed", "--mixed"),
        ("--keep", "--keep"),
        ("--hard", "--keep"),
    ];
    assert_eq!(RESET_MODES.len(), modes.len());
    for (mode, (run, undo_mode)) in RESET_MODES.iter().zip(modes) {
        let Action::Dialog(Dialog::Confirm {
            ops: steps, undo, ..
        }) = reset_action(&r, mode)
        else {
            return Err("a reset asks first".into());
        };
        assert_eq!(
            steps,
            ops(&[
                &[EXPECT_SYMREF, "HEAD", "refs/heads/main"],
                &[EXPECT, "HEAD", "h1"],
                &["reset", run, "c1"],
            ])
        );
        assert_eq!(undo, Undo::HeadMove { mode: undo_mode });
    }
    Ok(())
}

/// Every step these plans save reads back as the step it was built as: the guards as what they
/// expect, every other step as Git, also with operands that look like markers or options.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() -> Result<(), String> {
    use crate::repo::operations::{expected_ref, expected_symref, is_expectation};
    let plans = [
        undoable(cherry_pick_action(EXPECT, "x"))?.1,
        undoable(revert_action("-x", "x"))?.1,
        reset_steps("--hard", EXPECT_SYMREF, "HEAD", "h1"),
        reset_steps("--keep", "-c", "\0expect", "h2"),
    ];
    let mut guards = Vec::new();
    for step in plans.iter().flatten() {
        if let Some((name, tip)) = expected_ref(step) {
            guards.push(format!("{name}@{tip}"));
        } else if let Some((name, target, None)) = expected_symref(step) {
            guards.push(format!("{name}->{target}"));
        } else {
            let git = step.first().is_some_and(|word| !word.starts_with('\0'));
            assert!(git && !is_expectation(step), "{step:?}");
        }
    }
    assert_eq!(
        guards,
        ["HEAD->", "HEAD@h1", "HEAD->refs/heads/\0expect", "HEAD@h2"]
    );
    Ok(())
}
