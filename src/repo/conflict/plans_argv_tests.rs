//! The exact argv each conflict plan saves (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::conflict::keep_both::{Plan, Version, stage_steps};
use crate::repo::conflict::rerere::forget_ops;

#[test]
fn taking_a_side_and_marking_resolved_save_the_same_argv() {
    let literal = literal_path("a [b].txt");
    let add: &[&str] = &["--literal-pathspecs", "add", "--", "a [b].txt"];
    assert_eq!(
        take_side_steps("--theirs", "a [b].txt"),
        ops(&[&["checkout", "--theirs", "--", &literal], add])
    );
    assert_eq!(mark_resolved_steps("a [b].txt"), ops(&[add]));
}

#[test]
fn forgetting_a_resolution_saves_the_same_argv() {
    let literal = literal_path("-x*.txt");
    let redo: &[&str] = &["checkout", "-m", "--", &literal];
    assert_eq!(forget_ops("-x*.txt", false), ops(&[redo]));
    assert_eq!(
        forget_ops("-x*.txt", true),
        ops(&[&["rerere", "forget", "--", &literal], redo])
    );
}

fn version(target: &str, ignored: bool) -> Version {
    Version {
        origin: String::new(),
        oid: String::new(),
        executable: false,
        size: 0,
        target: target.to_owned(),
        taken: Vec::new(),
        ignored,
    }
}

#[test]
fn keeping_both_versions_saves_the_same_argv() {
    for ignored in [false, true] {
        let plan = Plan {
            path: "logo.png".to_owned(),
            ours: version("logo.main.png", false),
            theirs: version("logo.x.png", ignored),
        };
        let force: &[&str] = if ignored { &["-f"] } else { &[] };
        let add = [
            &["--literal-pathspecs", "add"],
            force,
            &["--", "logo.main.png", "logo.x.png"],
        ]
        .concat();
        assert_eq!(
            stage_steps(&plan),
            ops(&[
                &add,
                &["--literal-pathspecs", "rm", "-q", "-f", "--", "logo.png"]
            ])
        );
    }
}
