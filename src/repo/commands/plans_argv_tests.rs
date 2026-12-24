//! The exact argv the everyday commands save (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

const SWITCH: [&str; 2] = ["checkout", "--no-overwrite-ignore"];

fn custom(undo: Undo) -> [Vec<Vec<String>>; 2] {
    match undo {
        Undo::Custom { undo, redo } => [undo, redo],
        _ => Default::default(),
    }
}

#[test]
fn checking_out_saves_the_same_argv() {
    let to = |name| [&SWITCH[..], &[name, "--"]].concat();
    assert_eq!(checkout_steps("x"), ops(&[&to("x")]));
    assert_eq!(
        custom(checkout_undo("main", "x")),
        [ops(&[&to("main")]), ops(&[&to("x")])]
    );
    assert_eq!(checkout_undo("", "x"), Undo::None);
    let track = [
        &SWITCH[..],
        &["-b", "x", "--track", "refs/remotes/origin/x", "--"],
    ]
    .concat();
    assert_eq!(checkout_remote_steps("x", "origin/x"), ops(&[&track]));
    assert_eq!(
        custom(checkout_remote_undo("main", "x", "origin/x")),
        [ops(&[&to("main"), &["branch", "-d", "x"]]), ops(&[&track])]
    );
    assert_eq!(checkout_remote_undo("", "x", "origin/x"), Undo::None);
}

#[test]
fn checking_out_and_pulling_saves_the_same_argv() {
    let to = |name| [&SWITCH[..], &[name, "--"]].concat();
    let at: &[&str] = &["\0expect", "refs/heads/x", "a1"];
    let run = checkout_pull_steps("x", "a1");
    assert_eq!(run, ops(&[at, &to("x"), &["pull", "--ff-only"]]));
    assert_eq!(
        read_back(&run),
        ["expect-ref refs/heads/x a1", "git", "git"]
    );
    let merge = [
        "merge",
        "--ff-only",
        "--no-squash",
        "--no-overwrite-ignore",
        "refs/remotes/origin/x",
    ];
    assert_eq!(
        checkout_fast_forward_steps("x", "a1", "refs/remotes/origin/x"),
        ops(&[at, &to("x"), &merge])
    );
    let here: &[&str] = &["\0expect", "refs/heads/x", ""];
    assert_eq!(
        custom(checkout_pull_undo("main", "x", "a1", &run)),
        [
            ops(&[here, &to("main"), &["branch", "-f", "x", "a1"]]),
            run.clone()
        ]
    );
    assert_eq!(
        custom(checkout_pull_undo("x", "x", "a1", &run)),
        [
            ops(&[here, &to("x"), &["reset", "--keep", "a1"]]),
            run.clone()
        ]
    );
    assert_eq!(checkout_pull_undo("", "x", "a1", &run), Undo::None);
}

#[test]
fn tracking_and_continuing_save_the_same_argv() {
    assert_eq!(
        track_steps("x", "origin", "y"),
        ops(&[
            &["config", "branch.x.remote", "origin"],
            &["config", "branch.x.merge", "refs/heads/y"],
        ])
    );
    assert_eq!(continue_steps("am", false), ops(&[&["am", "--continue"]]));
    assert_eq!(
        continue_steps("rebase", true),
        ops(&[&["add", "-A"], &["rebase", "--continue"]])
    );
}

#[test]
fn committing_saves_the_same_argv() {
    let plain = CommitBox {
        summary: "s",
        body: "",
        amend: false,
        sign_off: false,
        stage_all: true,
        gerrit: Some(("refs/heads/x", "a1")),
    };
    assert_eq!(
        plain.steps(),
        ops(&[&["add", "-A"], &["commit", "-m", "s"]])
    );
    let amend = CommitBox {
        body: "b\nc",
        amend: true,
        sign_off: true,
        stage_all: false,
        ..plain
    };
    let args = ["commit", "--amend", "--signoff", "-m", "s", "-m", "b\nc"];
    let steps = amend.steps();
    assert_eq!(
        steps,
        ops(&[
            &["\0expect-symref", "HEAD", "refs/heads/x"],
            &["\0expect", "HEAD", "a1"],
            &[&["\0gerrit-amend"][..], &args].concat(),
        ])
    );
    let read = read_back(&steps);
    assert!(read[2].contains("GerritAmend"), "{read:?}");
    let plain_amend = CommitBox {
        gerrit: None,
        ..amend
    };
    assert_eq!(plain_amend.steps(), ops(&[&args]));
}
