//! The exact argv each branch deletion plan saves (#193). The expectations were taken from the
//! producers before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

/// The `EXPECT` marker, spelled out so the pins do not follow a change of the constant.
const EXPECT: &str = "\0expect";

fn branch() -> Branch {
    Branch {
        name: "feat".to_owned(),
        target: "t1".to_owned(),
        is_head: false,
        upstream: "origin/feat-up".to_owned(),
        track: String::new(),
    }
}

fn candidate(name: &str, remote: Option<(&str, &str, &str)>, track: &[&[&str]]) -> Candidate {
    Candidate {
        name: name.to_owned(),
        target: format!("t{name}"),
        remote: remote.map(|(r, n, at)| (r.to_owned(), n.to_owned(), at.to_owned())),
        track: ops(track),
        reasons: Vec::new(),
    }
}

#[test]
fn deleting_a_branch_here_saves_the_same_argv() {
    let seen = [EXPECT, "refs/heads/feat", "t1"];
    assert_eq!(
        delete_here(&branch()),
        Deletion {
            plain: ops(&[&seen, &["branch", "-d", "--", "feat"]]),
            forced: ops(&[&seen, &["branch", "-D", "--", "feat"]]),
            undo: ops(&[&["branch", "--", "feat", "t1"]]),
            redo: ops(&[
                &[EXPECT, "refs/heads/feat", ""],
                &["branch", "-D", "--", "feat"]
            ]),
        }
    );
}

#[test]
fn deleting_a_branch_here_and_on_the_remote_saves_the_same_argv() {
    let track = ops(&[
        &["config", "branch.feat.remote", "origin"],
        &["config", "branch.feat.merge", "refs/heads/feat-up"],
    ]);
    let seen: &[&str] = &[EXPECT, "refs/heads/feat", "t1"];
    let there: &[&str] = &[
        "push",
        "--force-with-lease=refs/heads/feat-up:r1",
        "origin",
        "--delete",
        "refs/heads/feat-up",
    ];
    let undo = [
        ops(&[
            &["push", "origin", "r1:refs/heads/feat-up"],
            &["branch", "--", "feat", "t1"],
        ]),
        track.clone(),
    ]
    .concat();
    assert_eq!(
        delete_with_remote(&branch(), "origin", "feat-up", "r1", track),
        Deletion {
            plain: ops(&[seen, &["branch", "-d", "--", "feat"], there]),
            forced: ops(&[seen, there, &["branch", "-D", "--", "feat"]]),
            undo,
            redo: ops(&[
                &[EXPECT, "refs/heads/feat", ""],
                seen,
                there,
                &["branch", "-D", "--", "feat"],
            ]),
        }
    );
}

#[test]
fn redoing_a_delete_saves_the_same_argv() {
    let steps = ops(&[&["branch", "-D", "--", "x"]]);
    assert_eq!(
        redo_delete("x", steps),
        ops(&[&[EXPECT, "refs/heads/x", ""], &["branch", "-D", "--", "x"]])
    );
}

#[test]
fn deleting_many_branches_here_and_on_their_remotes_saves_the_same_argv() {
    let chosen = [
        candidate("a", Some(("origin", "a", "ra")), &[&["config", "a"]]),
        candidate("b", Some(("fork", "b2", "rb")), &[]),
        candidate("c", Some(("origin", "c", "rc")), &[]),
        candidate("d", None, &[&["config", "d"]]),
    ];
    let chosen: Vec<&Candidate> = chosen.iter().collect();
    let guards = ops(&[
        &[EXPECT, "refs/heads/a", "ta"],
        &[EXPECT, "refs/heads/b", "tb"],
        &[EXPECT, "refs/heads/c", "tc"],
        &[EXPECT, "refs/heads/d", "td"],
        &["branch", "-f", "--", "a", "ta"],
        &["branch", "-f", "--", "b", "tb"],
        &["branch", "-f", "--", "c", "tc"],
        &["branch", "-f", "--", "d", "td"],
    ]);
    let origin = [
        "--force-with-lease=refs/heads/a:ra",
        "--force-with-lease=refs/heads/c:rc",
    ];
    let (o1, o2) = (origin[0], origin[1]);
    let remote = ops(&[
        &[
            "push",
            "--dry-run",
            "--atomic",
            o1,
            o2,
            "origin",
            "--delete",
            "refs/heads/a",
            "refs/heads/c",
        ],
        &[
            "push",
            "--dry-run",
            "--atomic",
            "--force-with-lease=refs/heads/b2:rb",
            "fork",
            "--delete",
            "refs/heads/b2",
        ],
        &[
            "push",
            "--atomic",
            o1,
            o2,
            "origin",
            "--delete",
            "refs/heads/a",
            "refs/heads/c",
        ],
        &[
            "push",
            "--atomic",
            "--force-with-lease=refs/heads/b2:rb",
            "fork",
            "--delete",
            "refs/heads/b2",
        ],
    ]);
    let here = ops(&[&["branch", "-D", "--", "a", "b", "c", "d"]]);
    let steps = [guards.clone(), remote, here.clone()].concat();
    let restore = ops(&[
        &["branch", "--", "a", "ta"],
        &["branch", "--", "b", "tb"],
        &["branch", "--", "c", "tc"],
        &["branch", "--", "d", "td"],
        &["config", "a"],
        &["config", "d"],
    ]);
    let back = ops(&[
        &[
            "push",
            "--atomic",
            "origin",
            "ra:refs/heads/a",
            "rc:refs/heads/c",
        ],
        &["push", "--atomic", "fork", "rb:refs/heads/b2"],
    ]);
    let learned = ops(&[
        &[EXPECT, "refs/heads/a", ""],
        &[EXPECT, "refs/heads/b", ""],
        &[EXPECT, "refs/heads/c", ""],
        &[EXPECT, "refs/heads/d", ""],
    ]);
    let (saved, undo) = delete_many(&chosen, true);
    assert_eq!(saved, steps);
    let expected = Undo::Custom {
        undo: [back, restore.clone()].concat(),
        redo: [learned.clone(), steps].concat(),
    };
    assert_eq!(undo, expected);
    let (saved, undo) = delete_many(&chosen, false);
    let steps = [guards, here].concat();
    assert_eq!(saved, steps);
    let expected = Undo::Custom {
        undo: restore,
        redo: [learned, steps].concat(),
    };
    assert_eq!(undo, expected);
}

#[test]
fn deleting_more_branches_than_one_command_takes_splits_them_as_before() {
    let chosen: Vec<Candidate> = (0..151)
        .map(|i| candidate(&i.to_string(), None, &[]))
        .collect();
    let chosen: Vec<&Candidate> = chosen.iter().collect();
    let (steps, _) = delete_many(&chosen, false);
    let lengths: Vec<usize> = steps.iter().skip(2 * 151).map(Vec::len).collect();
    assert_eq!(lengths, [3 + 150, 3 + 1]);
    assert_eq!(steps[2 * 151 + 1], ["branch", "-D", "--", "150"]);
}
