//! The exact argv each hotfix plan saves (#193), taken from the producers before they built
//! typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

fn at(name: &str, head: &str) -> At {
    At {
        name: name.to_owned(),
        head: head.to_owned(),
        remote_ref: format!("refs/heads/{name}"),
        upstream: None,
    }
}

fn finish() -> Finish {
    Finish {
        hotfix: At {
            upstream: Some(("origin".to_owned(), "refs/heads/hf".to_owned())),
            ..at("hotfix/2", "h1")
        },
        base_tag: None,
        tag: "v2".to_owned(),
        main: at("main", "m1"),
        develop: Some(at("dev", "d1")),
        changes: Vec::new(),
        conflicts: None,
        remote: Some("origin".to_owned()),
        tags: Vec::new(),
        sign: false,
    }
}

fn choices(all: bool) -> Choices {
    Choices {
        tag: " v2 ".to_owned(),
        notes: if all { "Nötes\n" } else { "" }.to_owned(),
        develop: all,
        delete: all,
        push: true,
        sign: !all,
    }
}

const HOTFIX: &str = "refs/heads/hotfix/2";

#[test]
fn finishing_saves_the_same_argv() {
    let f = finish();
    let message = |to: &str| merge_message("hotfix/2", to, "main");
    let merge = |to: &str| {
        ops(&[
            &["checkout", "--no-overwrite-ignore", to, "--"],
            &["merge", "--no-ff", "-m", &message(to), HOTFIX],
        ])
    };
    let guards = ops(&[
        &["\0expect-symref", "HEAD", HOTFIX],
        &["\0expect", HOTFIX, "h1"],
        &["\0expect", "refs/heads/main", "m1"],
        &["\0expect", "refs/heads/dev", "d1"],
    ]);
    let clean = "--cleanup=whitespace";
    let unsigned = ops(&[
        &[
            "-c",
            "tag.gpgSign=false",
            "tag",
            "-a",
            clean,
            "-m",
            "v2\n\nNötes",
            "--",
            "v2",
            "refs/heads/main",
        ],
        &["branch", "-D", "--", "hotfix/2"],
    ]);
    let steps = f.steps(&choices(true));
    assert_eq!(
        steps,
        [guards.clone(), merge("dev"), merge("main"), unsigned].concat()
    );
    let read = read_back(&steps);
    assert_eq!(read[0], format!("expect-symref HEAD {HOTFIX}"));
    assert!(read[4..].iter().all(|step| step == "git"), "{read:?}");
    let signed = ops(&[&[
        "tag",
        "-s",
        clean,
        "-m",
        "v2",
        "--",
        "v2",
        "refs/heads/main",
    ]]);
    assert_eq!(
        f.steps(&choices(false)),
        [guards[..3].to_vec(), merge("main"), signed].concat()
    );
}

#[test]
fn undoing_and_redoing_a_finish_save_the_same_argv() {
    let f = finish();
    assert_eq!(
        f.undo(&choices(true)),
        ops(&[
            &["\0expect-symref", "HEAD", "refs/heads/main"],
            &["\0expect", "refs/heads/main", ""],
            &["\0expect", "refs/heads/dev", ""],
            &["\0expect", "refs/tags/v2", ""],
            &["\0expect", HOTFIX, ""],
            &[
                "checkout",
                "--no-overwrite-ignore",
                "-b",
                "hotfix/2",
                "h1",
                "--",
            ],
            &["config", "branch.hotfix/2.remote", "origin"],
            &["config", "branch.hotfix/2.merge", "refs/heads/hf"],
            &["update-ref", "refs/heads/main", "m1"],
            &["update-ref", "refs/heads/dev", "d1"],
            &["tag", "-d", "v2"],
        ])
    );
    assert_eq!(
        f.undo(&choices(false)),
        ops(&[
            &["\0expect-symref", "HEAD", "refs/heads/main"],
            &["\0expect", "refs/heads/main", ""],
            &["\0expect", "refs/tags/v2", ""],
            &["checkout", "--no-overwrite-ignore", "hotfix/2", "--"],
            &["update-ref", "refs/heads/main", "m1"],
            &["tag", "-d", "v2"],
        ])
    );
    let merged = [("dev", "d2"), ("main", "m2")].map(|(n, a)| (n.to_owned(), a.to_owned()));
    assert_eq!(
        f.redo(&choices(true), &merged, "o1"),
        ops(&[
            &["\0expect-symref", "HEAD", HOTFIX],
            &["\0expect", HOTFIX, "h1"],
            &["\0expect", "refs/heads/main", "m1"],
            &["\0expect", "refs/heads/dev", "d1"],
            &["\0expect", "refs/tags/v2", ""],
            &["checkout", "--no-overwrite-ignore", "--detach", "m2", "--"],
            &["update-ref", "refs/heads/dev", "d2", "d1"],
            &["update-ref", "refs/heads/main", "m2", "m1"],
            &["update-ref", "refs/tags/v2", "o1", ""],
            &["checkout", "--no-overwrite-ignore", "main", "--"],
            &["branch", "-D", "--", "hotfix/2"],
        ])
    );
}

#[test]
fn recovering_a_stopped_finish_saves_the_same_argv() {
    let now = Now {
        head: "refs/heads/dev".to_owned(),
        merging: true,
        hotfix: None,
        branches: [("main", "m1"), ("dev", "d2")]
            .map(|(n, a)| (n.to_owned(), a.to_owned()))
            .to_vec(),
        tag: Some("o1".to_owned()),
    };
    assert_eq!(
        recover(&finish(), &choices(true), &now),
        Some(ops(&[
            &["merge", "--abort"],
            &["\0expect", HOTFIX, ""],
            &["branch", "hotfix/2", "h1"],
            &["config", "branch.hotfix/2.remote", "origin"],
            &["config", "branch.hotfix/2.merge", "refs/heads/hf"],
            &["\0expect-symref", "HEAD", "refs/heads/dev"],
            &["checkout", "--no-overwrite-ignore", "hotfix/2", "--"],
            &["update-ref", "refs/heads/dev", "d1", "d2"],
            &["update-ref", "-d", "refs/tags/v2", "o1"],
        ]))
    );
    let untouched = Now {
        head: HOTFIX.to_owned(),
        hotfix: Some("h1".to_owned()),
        ..Now::default()
    };
    assert_eq!(recover(&finish(), &choices(true), &untouched), None);
}

#[test]
fn pushing_a_finish_saves_the_same_argv() {
    let args = [
        "push",
        "--atomic",
        "--",
        "origin",
        "refs/heads/main:refs/heads/main",
        "refs/heads/dev:refs/heads/dev",
        "refs/tags/v2:refs/tags/v2",
    ];
    assert_eq!(
        finish().push(&choices(true)),
        Some(args.map(str::to_owned).to_vec())
    );
}
