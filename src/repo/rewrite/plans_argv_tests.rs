//! The exact argv each rewrite plan saves (#193). The expectations were taken from the producers
//! before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

const MAIN: &str = "refs/heads/main";
const ON_MAIN: [&str; 3] = ["\0expect-symref", "HEAD", MAIN];

fn command(args: &[&str]) -> Vec<String> {
    ops(&[args]).concat()
}

#[test]
fn a_prepared_rebase_saves_the_same_argv() {
    let rebase = ["-c", "sequence.editor=cp x", "rebase", "-i", "c1^"];
    assert_eq!(
        guarded_rewrite(MAIN, "h1", command(&rebase)),
        ops(&[&ON_MAIN, &["\0expect", "HEAD", "h1"], &rebase])
    );
    // Detached: the guard expects no branch.
    assert_eq!(
        guarded_rewrite("", "h1", command(&rebase)),
        ops(&[
            &["\0expect-symref", "HEAD", ""],
            &["\0expect", "HEAD", "h1"],
            &rebase
        ])
    );
}

#[test]
fn amending_a_message_saves_the_same_argv() {
    let amend = ["commit", "--amend", "--only", "--allow-empty", "-m"];
    let head: &[&str] = &["\0expect", "HEAD", "h1"];
    assert_eq!(
        amend_message_steps(MAIN, "h1", "subject", false),
        ops(&[&ON_MAIN, head, &[&amend[..], &["subject"]].concat()])
    );
    assert_eq!(
        amend_message_steps(MAIN, "h1", "-s\n\nbödy\n\nmore", false),
        ops(&[
            &ON_MAIN,
            head,
            &[&amend[..], &["-s", "-m", "bödy\n\nmore"]].concat()
        ])
    );
    let gerrit = [&["\0gerrit-amend"], &amend[..], &["subject"]].concat();
    assert_eq!(
        amend_message_steps(MAIN, "h1", "subject", true),
        ops(&[&ON_MAIN, head, &gerrit])
    );
}

#[test]
fn a_plain_rebase_saves_the_same_argv() {
    assert_eq!(
        plain_rebase_steps(MAIN, "h1", "o1"),
        ops(&[
            &ON_MAIN,
            &["\0expect", "HEAD", "h1"],
            &["rebase", "--end-of-options", "o1"]
        ])
    );
}

#[test]
fn undoing_a_rebase_that_moved_branches_along_saves_the_same_argv() -> Result<(), String> {
    let refs = [("a0", "refs/heads/a"), ("b0", "refs/heads/-b")]
        .map(|(before, name)| (before.to_owned(), name.to_owned()));
    let steps = plain_rebase_steps(MAIN, "h1", "o1");
    let Undo::Custom { undo, redo } = moved_refs_undo(MAIN, "h1", &refs, &steps) else {
        return Err("no undo of its own".into());
    };
    assert_eq!(
        undo,
        ops(&[
            &ON_MAIN,
            &["\0expect", "HEAD", ""],
            &["\0expect", "refs/heads/a", ""],
            &["\0expect", "refs/heads/-b", ""],
            &["reset", "-q", "--keep", "h1"],
            &["update-ref", "refs/heads/a", "a0"],
            &["update-ref", "refs/heads/-b", "b0"],
        ])
    );
    let guards = ops(&[
        &["\0expect", "refs/heads/a", "a0"],
        &["\0expect", "refs/heads/-b", "b0"],
    ]);
    assert_eq!(redo, [guards, steps].concat());
    assert_eq!(
        read_back(&undo),
        [
            "expect-symref HEAD refs/heads/main",
            "expect-ref HEAD ",
            "expect-ref refs/heads/a ",
            "expect-ref refs/heads/-b ",
            "git",
            "git",
            "git",
        ]
    );
    Ok(())
}

#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    let on_main = "expect-symref HEAD refs/heads/main";
    assert_eq!(
        read_back(&plain_rebase_steps(MAIN, "\0try", "\0expect")),
        [on_main, "expect-ref HEAD \0try", "git"]
    );
    let amend = read_back(&amend_message_steps(MAIN, "h1", "\0try", true));
    assert_eq!(amend[..2], [on_main, "expect-ref HEAD h1"]);
    assert!(amend[2].starts_with("GerritAmend"), "{amend:?}");
    assert_eq!(
        read_back(&amend_message_steps(MAIN, "h1", "\0try", false))[2],
        "git"
    );
}
