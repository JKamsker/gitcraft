//! The exact argv each fork plan saves (#193), taken from the producers before they built typed
//! steps. A fork guard is pinned as `guard::Destination` writes it: its marker is private there.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

fn destination(name: &str) -> Destination {
    Destination {
        name: name.to_owned(),
        fetch: vec![format!("https://x.invalid/{name}")],
        push: vec![format!("https://x.invalid/{name}")],
    }
}

fn rebase() -> Rebase {
    Rebase {
        local: "ann/-fix".to_owned(),
        fork: "ann".to_owned(),
        branch: "fix".to_owned(),
        onto: "refs/remotes/origin/main".to_owned(),
        head: "h1".to_owned(),
        seen: "s1".to_owned(),
        tracking: "refs/remotes/ann/fix".to_owned(),
        behind: 1,
        destinations: vec![destination("origin"), destination("ann")],
        base_head: "b1".to_owned(),
    }
}

const LOCAL: &str = "refs/heads/ann/-fix";
const SYMREF: [&str; 3] = ["\0expect-symref", "HEAD", LOCAL];
const REBASE: [&str; 4] = ["-c", "rebase.updateRefs=false", "rebase", "b1"];

/// The guards of both destinations, then `steps`.
fn guarded(steps: &[&[&str]]) -> Vec<Vec<String>> {
    let guards = ["origin", "ann"].map(|name| {
        vec![
            "\0fork-destination".to_owned(),
            serde_json::to_string(&destination(name)).unwrap_or_default(),
        ]
    });
    [guards.to_vec(), ops(steps)].concat()
}

fn push<'a>(lease: &'a str, refspec: &'a str) -> [&'a str; 5] {
    ["push", lease, "--", "ann", refspec]
}

#[test]
fn rebasing_and_pushing_save_the_same_argv() {
    let r = rebase();
    let at_head: &[&str] = &["\0expect", LOCAL, "h1"];
    let lease = "--force-with-lease=refs/heads/fix:s1";
    assert_eq!(r.local_steps(), guarded(&[&SYMREF, at_head, &REBASE]));
    let whole = push(lease, "refs/heads/ann/-fix:refs/heads/fix");
    assert_eq!(r.steps(), guarded(&[&SYMREF, at_head, &REBASE, &whole]));
    let tip = push(lease, "t1:refs/heads/fix");
    assert_eq!(
        r.push_now("t1"),
        guarded(&[&SYMREF, &["\0expect", LOCAL, "t1"], &tip])
    );
}

#[test]
fn undoing_and_redoing_a_fork_rebase_save_the_same_argv() {
    let r = rebase();
    let moved: &[&str] = &["\0expect", LOCAL, ""];
    let tracked: &[&str] = &["\0expect", "refs/remotes/ann/fix", ""];
    let back = push(
        "--force-with-lease=refs/heads/fix:\0fork-pushed-tip",
        "h1:refs/heads/fix",
    );
    assert_eq!(r.fork_undo_steps(), guarded(&[tracked, &back]));
    let reset: &[&str] = &["reset", "--keep", "h1"];
    assert_eq!(
        r.undo_steps(),
        guarded(&[&SYMREF, moved, tracked, &back, reset])
    );
    let again = push(
        "--force-with-lease=refs/heads/fix:h1",
        "refs/heads/ann/-fix:refs/heads/fix",
    );
    assert_eq!(r.redo_steps(), guarded(&[&SYMREF, moved, &REBASE, &again]));
    assert_eq!(
        r.local_undo("n1"),
        (
            ops(&[&SYMREF, &["\0expect", LOCAL, "n1"], reset]),
            ops(&[
                &SYMREF,
                &["\0expect", LOCAL, "h1"],
                &["reset", "--keep", "n1"]
            ]),
        )
    );
}

#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    let read = read_back(&rebase().undo_steps());
    assert!(
        read[..2].iter().all(|s| s.contains("ForkDestination")),
        "{read:?}"
    );
    assert_eq!(
        read[2..],
        [
            "expect-symref HEAD refs/heads/ann/-fix",
            "expect-ref refs/heads/ann/-fix ",
            "expect-ref refs/remotes/ann/fix ",
            "git",
            "git",
        ]
    );
}

fn fork() -> ForkInfo {
    ForkInfo {
        number: 7,
        cross: true,
        owner: "ann".into(),
        repo_path: "ann/app".into(),
        clone_https: "https://example.org/ann/app.git".into(),
        clone_ssh: "git@example.org:ann/app.git".into(),
        branch: "fix".into(),
        base: "main".into(),
        maintainers_can_edit: true,
        ..ForkInfo::default()
    }
}

#[test]
fn checking_out_a_fork_saves_the_same_argv() -> Result<(), String> {
    let hosting = Hosting {
        forge: crate::forge::Forge::GitHub,
        host: "example.org".into(),
        path: "acme/app".into(),
        web: "https://example.org".into(),
    };
    let url = "https://example.org/ann/app.git";
    let new = checkout(
        &fork(),
        &[],
        &Setup::default(),
        &[],
        "-main",
        Some(&hosting),
    )?;
    let guard = CheckoutDestination::new(
        "ann",
        url,
        true,
        &Hosting {
            path: "ann/app".into(),
            ..hosting
        },
    )
    .step();
    assert_eq!(guard[0], "\0fork-checkout");
    let steps = ops(&[
        &["remote", "add", "--", "ann", url],
        &["config", "remote.ann.gitcraftFork", "true"],
        &["fetch", "--", "ann", "+refs/heads/fix:refs/remotes/ann/fix"],
        &[
            "checkout",
            "--no-overwrite-ignore",
            "-b",
            "fix",
            "--track",
            "refs/remotes/ann/fix",
        ],
        &["config", "branch.fix.pushRemote", "ann"],
    ]);
    assert_eq!(new.steps, [vec![guard.clone()], steps].concat());
    let undo = ops(&[
        &["checkout", "--no-overwrite-ignore", "-main", "--"],
        &["\0expect", "refs/heads/fix", ""],
        &["branch", "-D", "--", "fix"],
        &["remote", "remove", "--", "ann"],
    ]);
    assert_eq!(new.undo, [vec![guard], undo].concat());
    let read = read_back(&new.undo);
    assert!(read[0].contains("ForkCheckout"), "{read:?}");
    assert_eq!(
        read[1..],
        ["git", "expect-ref refs/heads/fix ", "git", "git"]
    );
    Ok(())
}

#[test]
fn checking_out_a_branch_set_up_for_the_fork_saves_the_same_argv() -> Result<(), String> {
    let remotes = [Remote {
        name: "ann".into(),
        url: "https://example.org/ann/app.git".into(),
    }];
    let setup = parse_setup(
        "branch.mine.remote\nann\0branch.mine.merge\nrefs/heads/fix\0\
         branch.mine.pushremote\nann\0",
    );
    let known = checkout(&fork(), &remotes, &setup, &[], "main", None)?;
    assert_eq!(
        known.steps,
        ops(&[
            &["fetch", "--", "ann", "+refs/heads/fix:refs/remotes/ann/fix"],
            &["checkout", "--no-overwrite-ignore", "mine", "--"],
        ])
    );
    assert_eq!(
        known.undo,
        ops(&[&["checkout", "--no-overwrite-ignore", "main", "--"]])
    );
    Ok(())
}

#[test]
fn tidying_unused_fork_remotes_saves_the_same_argv() {
    let remotes = [Remote {
        name: "ann".into(),
        url: "u".into(),
    }];
    assert_eq!(
        tidy(&remotes, &["ann".to_owned(), "gone".to_owned()]),
        (
            ops(&[&["remote", "remove", "--", "ann"]]),
            ops(&[
                &["remote", "add", "--", "ann", "u"],
                &["config", "remote.ann.gitcraftFork", "true"],
            ])
        )
    );
}
