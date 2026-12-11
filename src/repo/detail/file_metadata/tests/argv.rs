//! The exact argv a two-step rename saves, and its undo (#193). The expectations were taken from
//! the producer before it built typed steps, so building it typed changes no byte of a plan.

use super::*;
use crate::git::file_metadata as meta;

/// The `TRY` marker, spelled out so the pins do not follow a change of the constant.
const TRY: &str = "\0try";

fn plan(from: &str, to: &str, via: Option<&str>) -> meta::Plan {
    meta::Plan {
        label: format!("Rename {from} to {to}"),
        ops: vec![vec!["mv".into(), from.into(), to.into()]],
        undo: vec![vec!["mv".into(), to.into(), from.into()]],
        from: from.into(),
        to: to.into(),
        executable: false,
        via: via.map(str::to_owned),
    }
}

/// The steps of moving `from` to `to` through `via`, rolled back should the second move fail.
fn two_step(from: &str, via: &str, to: &str) -> Vec<Vec<String>> {
    let note = format!("Couldn't rename {via} to {to}; moved it back to {from}");
    crate::repo::ops(&[
        &["mv", "--", from, via],
        &[TRY, note.as_str(), "mv", "--", via, to],
        &["mv", "-k", "--", via, from],
        &[
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            to,
        ],
    ])
}

#[test]
fn a_two_step_rename_saves_the_same_argv() {
    crate::i18n::set_language("en-US");
    let via = ".Name.rs.gitcraft-case-rename";
    let rolled = flow::rolled_back(plan("a/Name.rs", "a/name.rs", Some(via)));
    assert_eq!(rolled.ops, two_step("a/Name.rs", via, "a/name.rs"));
    assert_eq!(rolled.undo, two_step("a/name.rs", via, "a/Name.rs"));
    // Everything else is kept as planned.
    let kept = meta::Plan {
        ops: rolled.ops.clone(),
        undo: rolled.undo.clone(),
        ..plan("a/Name.rs", "a/name.rs", Some(via))
    };
    assert_eq!(rolled, kept);
}

#[test]
fn a_two_step_rename_of_unusual_names_saves_the_same_argv() {
    crate::i18n::set_language("en-US");
    // Names that look like options or markers stay operands.
    let rolled = flow::rolled_back(plan("-X", "\0expect", Some("[v]")));
    assert_eq!(rolled.ops, two_step("-X", "[v]", "\0expect"));
    assert_eq!(rolled.undo, two_step("\0expect", "[v]", "-X"));
}

#[test]
fn a_rename_with_no_temporary_path_is_kept_as_planned() {
    let planned = plan("a", "b", None);
    assert_eq!(flow::rolled_back(planned.clone()), planned);
}
