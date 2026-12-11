//! The exact argv each push and pull plan saves (#193). The expectations were taken from the
//! producers before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

/// The `EXPECT` marker, spelled out so the pins do not follow a change of the constant.
const EXPECT: &str = "\0expect";

fn target(remote: &str, branch: &str) -> Target {
    Target {
        remote: remote.to_owned(),
        branch: branch.to_owned(),
    }
}

fn rejection(if_includes: bool, publish: bool) -> Rejection {
    Rejection {
        branch: "main".to_owned(),
        local: "l1".to_owned(),
        target: target("origin", "trunk"),
        remote: "r1".to_owned(),
        ahead: 1,
        behind: 1,
        shape: check::Shape::Diverged,
        missing: Vec::new(),
        if_includes,
        publish,
        moved: false,
    }
}

#[test]
fn plain_and_renamed_pushes_save_the_same_argv() {
    assert_eq!(tracked_push_ops(), ops(&[&["push", "--porcelain"]]));
    let renamed = ["push", "--", "fork", "refs/heads/x:refs/heads/y"].map(str::to_owned);
    assert_eq!(
        renamed_push_ops(renamed.to_vec()),
        ops(&[&[
            "push",
            "--porcelain",
            "--",
            "fork",
            "refs/heads/x:refs/heads/y"
        ]])
    );
}

#[test]
fn a_first_push_saves_the_same_argv() {
    assert_eq!(
        publish_ops("-x", "up stream"),
        ops(&[&[
            "-c",
            "push.default=simple",
            "push",
            "--porcelain",
            "-u",
            "--",
            "up stream",
            "refs/heads/-x",
        ]])
    );
}

#[test]
fn an_explicit_push_saves_the_same_argv() {
    let to = target("origin", "trunk");
    let (attempt, steps) = explicit_push("main", &to, false, "Push");
    assert_eq!(
        steps,
        ops(&[&[
            "push",
            "--porcelain",
            "--",
            "origin",
            "refs/heads/main:refs/heads/trunk"
        ]])
    );
    assert!(!attempt.publish && attempt.target == Some(to.clone()));
    let (_, steps) = explicit_push("main", &to, true, "Push");
    assert_eq!(
        steps,
        ops(&[&[
            "push",
            "--porcelain",
            "-u",
            "--",
            "origin",
            "refs/heads/main:refs/heads/trunk"
        ]])
    );
}

#[test]
fn pulls_save_the_same_argv() {
    let cases: [(PullMode, &[&str]); 3] = [
        (
            PullMode::Merge,
            &["pull", "--no-rebase", "--ff", "--no-edit"],
        ),
        (PullMode::FastForwardOnly, &["pull", "--ff-only"]),
        (PullMode::Rebase, &["pull", "--rebase", "--autostash"]),
    ];
    for (mode, args) in cases {
        assert_eq!(mode.steps(), ops(&[args]), "{mode:?}");
        let from = [args, &["origin", "refs/heads/-x"]].concat();
        assert_eq!(
            pull_from(mode, &target("origin", "-x")),
            ops(&[&from]),
            "{mode:?}"
        );
    }
}

#[test]
fn a_force_push_saves_the_same_argv() {
    let push = |lease_extra: &[&str]| -> Vec<String> {
        [
            &[
                "push",
                "--porcelain",
                "--force-with-lease=refs/heads/trunk:r1",
            ][..],
            lease_extra,
            &["--", "origin", "l1:refs/heads/trunk"],
        ]
        .concat()
        .into_iter()
        .map(str::to_owned)
        .collect()
    };
    let guard = ops(&[&[EXPECT, "refs/heads/main", "l1"]]).remove(0);
    assert_eq!(
        force_push_ops(&rejection(false, false)),
        vec![guard.clone(), push(&[])]
    );
    assert_eq!(
        force_push_ops(&rejection(true, true)),
        [
            vec![guard, push(&["--force-if-includes"])],
            ops(&[
                &["config", "branch.main.remote", "origin"],
                &["config", "branch.main.merge", "refs/heads/trunk"],
            ]),
        ]
        .concat()
    );
}

/// Every step these plans save reads back as the step it was built as: the force push's guard
/// as the expectation of the branch at the commit checked, every other step as Git, also with
/// operands that look like markers or options.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let to = target(EXPECT, "-x");
    let renamed = ["push", "--", EXPECT, "-x"].map(str::to_owned).to_vec();
    for steps in [
        tracked_push_ops(),
        renamed_push_ops(renamed),
        publish_ops("-x", EXPECT),
        explicit_push(EXPECT, &to, true, "Push").1,
        pull_from(PullMode::Rebase, &to),
        PullMode::Merge.steps(),
    ] {
        assert_eq!(read_back(&steps), ["git"], "{steps:?}");
    }
    assert_eq!(
        read_back(&force_push_ops(&rejection(true, true))),
        ["expect-ref refs/heads/main l1", "git", "git", "git"]
    );
}
