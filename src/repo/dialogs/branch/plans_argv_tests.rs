//! The exact argv each branch and tag dialog plan saves (#193). The expectations were taken from
//! the producers before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

/// The `EXPECT` marker, spelled out so the pins do not follow a change of the constant.
const EXPECT: &str = "\0expect";

fn custom(undo: Vec<Vec<String>>, redo: Vec<Vec<String>>) -> Undo {
    Undo::Custom { undo, redo }
}

#[test]
fn creating_a_branch_saves_the_same_argv() {
    let create: &[&str] = &["branch", "feat", "c1"];
    assert_eq!(
        create_branch("feat", "c1", false, "main"),
        Planned {
            ops: ops(&[create]),
            undo: custom(
                ops(&[
                    &[EXPECT, "refs/heads/feat", "c1"],
                    &["branch", "-D", "--", "feat"],
                ]),
                ops(&[create]),
            ),
        }
    );
}

#[test]
fn creating_and_switching_to_a_branch_saves_the_same_argv() {
    let switch: &[&str] = &["switch", "--no-overwrite-ignore", "-c", "feat", "c1"];
    assert_eq!(
        create_branch("feat", "c1", true, "main"),
        Planned {
            ops: ops(&[switch]),
            undo: custom(
                ops(&[
                    &[EXPECT, "refs/heads/feat", "c1"],
                    &["checkout", "--no-overwrite-ignore", "main", "--"],
                    &["branch", "-D", "--", "feat"],
                ]),
                ops(&[switch]),
            ),
        }
    );
}

#[test]
fn undoing_a_branch_made_from_no_checkout_saves_the_same_argv() {
    // Nothing to switch back to (an unborn or unknown checkout): only the guarded delete.
    let guarded_delete = ops(&[
        &[EXPECT, "refs/heads/feat", "c1"],
        &["branch", "-D", "--", "feat"],
    ]);
    assert_eq!(create_branch_undo("feat", "c1", true, ""), guarded_delete);
    assert_eq!(create_branch_undo("feat", "c1", false, ""), guarded_delete);
    // A name that looks like an option or a marker stays an operand.
    assert_eq!(
        create_branch_undo("-x", "c1", true, "\0expect"),
        ops(&[
            &[EXPECT, "refs/heads/-x", "c1"],
            &["checkout", "--no-overwrite-ignore", "\0expect", "--"],
            &["branch", "-D", "--", "-x"],
        ])
    );
}

#[test]
fn creating_an_annotated_tag_saves_the_same_argv() {
    let create: &[&str] = &["tag", "-a", "-m", "summary\nbody", "v1", "c1"];
    assert_eq!(
        tag("v1", "c1", "  summary\nbody\n", None),
        Planned {
            ops: ops(&[create]),
            undo: custom(ops(&[&["tag", "-d", "v1"]]), ops(&[create])),
        }
    );
}

#[test]
fn creating_a_lightweight_tag_saves_the_same_argv() {
    let create: &[&str] = &["tag", "v1", "c1"];
    for message in ["", " \n\t"] {
        assert_eq!(
            tag("v1", "c1", message, None),
            Planned {
                ops: ops(&[create]),
                undo: custom(ops(&[&["tag", "-d", "v1"]]), ops(&[create])),
            }
        );
    }
}

#[test]
fn creating_and_pushing_a_tag_saves_the_same_argv() {
    // The push is not undone or redone: undo deletes the tag here only.
    let create: &[&str] = &["tag", "-a", "-m", "notes", "v1", "c1"];
    assert_eq!(
        tag("v1", "c1", "notes", Some("origin")),
        Planned {
            ops: ops(&[create, &["push", "origin", "refs/tags/v1"]]),
            undo: custom(ops(&[&["tag", "-d", "v1"]]), ops(&[create])),
        }
    );
    let create: &[&str] = &["tag", "v1", "c1"];
    assert_eq!(
        tag("v1", "c1", "", Some("fork")),
        Planned {
            ops: ops(&[create, &["push", "fork", "refs/tags/v1"]]),
            undo: custom(ops(&[&["tag", "-d", "v1"]]), ops(&[create])),
        }
    );
}

#[test]
fn renaming_a_branch_saves_the_same_argv() {
    let rename: &[&str] = &["branch", "-m", "old", "new"];
    assert_eq!(
        rename_branch("old", "new", &[]),
        Planned {
            ops: ops(&[rename]),
            undo: custom(ops(&[&["branch", "-m", "new", "old"]]), ops(&[rename])),
        }
    );
}

#[test]
fn renaming_a_branch_with_stacked_children_saves_the_same_argv() {
    let children = ["a".to_owned(), "b/c".to_owned()];
    let parent = |child: &str, to: &str| {
        [
            "config".to_owned(),
            "--local".to_owned(),
            "--replace-all".to_owned(),
            format!("branch.{child}.gitcraft-parent"),
            to.to_owned(),
        ]
        .to_vec()
    };
    let forward = [
        ops(&[&["branch", "-m", "old", "new"]]),
        vec![parent("a", "new"), parent("b/c", "new")],
    ]
    .concat();
    let back = [
        ops(&[&["branch", "-m", "new", "old"]]),
        vec![parent("a", "old"), parent("b/c", "old")],
    ]
    .concat();
    assert_eq!(
        rename_branch("old", "new", &children),
        Planned {
            ops: forward.clone(),
            undo: custom(back, forward),
        }
    );
}

/// The step lists of `plan`: what it runs, and its undo and redo.
fn step_lists(plan: Planned) -> Vec<Vec<Vec<String>>> {
    match plan.undo {
        Undo::Custom { undo, redo } => vec![plan.ops, undo, redo],
        _ => vec![plan.ops],
    }
}

/// Every step these plans save reads back as the step it was built as: the guard as the
/// expectation of the new branch at its commit, every other step as Git, also with operands
/// that look like markers or options.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::{expected_ref, is_expectation};
    let children = ["a".to_owned()];
    let plans = [
        create_branch("-x", "c1", true, EXPECT),
        create_branch("feat", "c1", false, "main"),
        tag("v1", "c1", EXPECT, Some("origin")),
        tag("-v", "c1", "", None),
        rename_branch("old", EXPECT, &children),
    ];
    let mut guards = Vec::new();
    for steps in plans.into_iter().flat_map(step_lists) {
        for step in &steps {
            match expected_ref(step) {
                Some(guard) => guards.push(guard.0.to_owned() + "@" + guard.1),
                None => {
                    let git = step.first().is_some_and(|word| !word.starts_with('\0'));
                    assert!(git && !is_expectation(step), "{step:?}");
                }
            }
        }
    }
    assert_eq!(guards, ["refs/heads/-x@c1", "refs/heads/feat@c1"]);
}
