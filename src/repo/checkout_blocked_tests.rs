use super::*;
use crate::git::{Area, StatusFile, WorkStatus};
use crate::repo::ops;

const BOTH: &str = "error: Your local changes to the following files would be overwritten by checkout:\n\
    \tsrc/a.rs\n\
    \t\"sp ace.txt\"\n\
    Please commit your changes or stash them before you switch branches.\n\
    error: The following untracked working tree files would be overwritten by checkout:\n\
    \tsrc/site/data.json\n\
    \tnew/file.txt\n\
    Please move or remove them before you switch branches.\n\
    Aborting\n";

fn untracked(path: &str) -> StatusFile {
    StatusFile {
        path: path.to_owned(),
        old_path: None,
        code: '?',
        area: Area::Untracked,
    }
}

fn blocked(blockers: Blockers) -> BlockedCheckout {
    BlockedCheckout {
        label: "Checkout develop".to_owned(),
        ops: ops(&[&["checkout", "--no-overwrite-ignore", "develop", "--"]]),
        undo: Undo::None,
        blockers,
    }
}

#[test]
fn both_lists_are_read_and_anything_else_is_not_a_blocked_checkout() -> Result<(), String> {
    let (changed, listed) = parse(BOTH).ok_or("not read as a blocked checkout")?;
    assert_eq!(changed, ["src/a.rs", "sp ace.txt"]);
    assert_eq!(listed, ["src/site/data.json", "new/file.txt"]);
    let only = "error: The following untracked working tree files would be removed by \
                checkout:\n\tgone.txt\nPlease move or remove them before you switch \
                branches.\nAborting";
    assert_eq!(parse(only), Some((vec![], vec!["gone.txt".to_owned()])));
    assert_eq!(
        parse("error: pathspec 'x' did not match any file(s) known to git"),
        None
    );
    Ok(())
}

#[test]
fn untracked_files_status_does_not_show_are_the_ignored_ones() -> Result<(), String> {
    let work = WorkStatus {
        unstaged: vec![untracked("new/")],
        ..Default::default()
    };
    let (changed, listed) = parse(BOTH).ok_or("not read as a blocked checkout")?;
    let b = Blockers::sort(changed, listed, &work);
    assert_eq!(b.untracked, ["new/file.txt"]);
    assert_eq!(b.ignored, ["src/site/data.json"]);
    Ok(())
}

#[test]
fn only_ignored_files_in_the_way_are_carried_or_overwritten_by_plain_checkout() {
    let b = blocked(Blockers {
        ignored: vec!["data.json".into()],
        ..Default::default()
    });
    assert_eq!(
        b.blockers.choices(),
        [Choice::Carry, Choice::OverwriteIgnored]
    );
    assert_eq!(
        b.retry(Choice::OverwriteIgnored),
        ops(&[&["checkout", "develop", "--"]])
    );
}

#[test]
fn changes_can_come_along_be_stashed_or_be_discarded() {
    let b = blocked(Blockers {
        changed: vec!["a.rs".into()],
        ..Default::default()
    });
    assert_eq!(
        b.blockers.choices(),
        [Choice::Carry, Choice::Stash, Choice::Force]
    );
    // Nothing saved: changes the target has are merged along.
    assert_eq!(
        b.retry(Choice::Carry),
        ops(&[&["checkout", "--merge", "develop", "--"]])
    );
    assert_eq!(
        b.retry(Choice::Stash),
        ops(&[
            &[
                "stash",
                "push",
                "--include-untracked",
                "-m",
                "Before Checkout develop"
            ],
            &["checkout", "--no-overwrite-ignore", "develop", "--"],
        ])
    );
    assert_eq!(
        b.retry(Choice::Force),
        ops(&[&["checkout", "-f", "develop", "--"]])
    );
}

#[test]
fn untracked_files_rule_out_carrying_and_ignored_ones_rule_out_stashing() {
    let both = blocked(Blockers {
        changed: vec!["a.rs".into()],
        untracked: vec!["new.txt".into()],
        ignored: vec!["data.json".into()],
    });
    assert_eq!(both.blockers.choices(), [Choice::Force]);
    let ignored = blocked(Blockers {
        changed: vec!["a.rs".into()],
        ignored: vec!["data.json".into()],
        ..Default::default()
    });
    assert_eq!(ignored.blockers.choices(), [Choice::Carry, Choice::Force]);
    let untracked = blocked(Blockers {
        untracked: vec!["new.txt".into()],
        ..Default::default()
    });
    assert_eq!(untracked.blockers.choices(), [Choice::Stash, Choice::Force]);
    // Only overwriting and forcing let the checkout replace ignored files.
    assert_eq!(
        ignored.retry(Choice::Stash)[1],
        ["checkout", "--no-overwrite-ignore", "develop", "--"]
    );
}

#[test]
fn the_checkout_step_is_changed_wherever_it_is_and_the_rest_kept() {
    let mut b = blocked(Blockers {
        changed: vec!["a.rs".into()],
        ..Default::default()
    });
    b.ops = ops(&[
        &[
            "checkout",
            "--no-overwrite-ignore",
            "-b",
            "feat",
            "--track",
            "origin/feat",
            "--",
        ],
        &["pull", "--ff-only"],
    ]);
    let forced = b.retry(Choice::Force);
    assert_eq!(forced[0][..3], ["checkout", "-f", "-b"]);
    assert_eq!(forced[1], ["pull", "--ff-only"]);
}

#[test]
fn a_checkout_after_steps_that_change_the_repository_offers_no_retry() {
    let checkout = ["checkout", "--no-overwrite-ignore", "develop", "--"];
    assert!(retryable(&ops(&[&checkout])));
    let check = crate::repo::operations::expect_ref("refs/heads/develop");
    assert!(retryable(&[check, checkout.map(str::to_owned).to_vec()]));
    assert!(!retryable(&ops(&[
        &["remote", "add", "fork", "https://example.invalid/fork.git"],
        &checkout,
    ])));
    assert!(!retryable(&ops(&[&["pull", "--ff-only"]])));
}

/// The exact argv every retry of a guarded checkout saves (#193): the guard and the steps after
/// the checkout stay as they were, the stash goes first, the carried files around the checkout.
#[test]
fn a_guarded_checkout_retried_any_way_saves_the_same_argv() {
    let guard: &[&str] = &["\0expect", "refs/heads/develop", "c1"];
    let pull: &[&str] = &["pull", "--ff-only"];
    let mut b = blocked(Blockers {
        changed: vec!["a.rs".into(), "gone.rs".into()],
        ..Default::default()
    });
    b.ops = ops(&[
        guard,
        &["checkout", "--no-overwrite-ignore", "develop", "--"],
        pull,
    ]);
    assert_eq!(
        b.retry(Choice::Stash),
        ops(&[
            &[
                "stash",
                "push",
                "--include-untracked",
                "-m",
                "Before Checkout develop"
            ],
            guard,
            &["checkout", "--no-overwrite-ignore", "develop", "--"],
            pull,
        ])
    );
    assert_eq!(
        b.retry(Choice::Force),
        ops(&[guard, &["checkout", "-f", "develop", "--"], pull])
    );
    assert_eq!(
        b.retry(Choice::OverwriteIgnored),
        ops(&[guard, &["checkout", "develop", "--"], pull])
    );
    let carried = carry::Carried {
        saved: vec![carry::Saved {
            path: "-x".to_owned(),
            blob: "b1".to_owned(),
            mode: "100644".to_owned(),
        }],
        untrack: vec!["gone.rs".into()],
    };
    assert_eq!(
        b.carry(&carried),
        ops(&[
            guard,
            &["rm", "--cached", "-q", "--", ":(literal)gone.rs"],
            &["checkout", "--merge", "develop", "--"],
            &["update-index", "--add", "--cacheinfo", "100644,b1,-x"],
            &["checkout-index", "-f", "--", "-x"],
            &["reset", "-q", "--", ":(literal)-x"],
            pull,
        ])
    );
}

/// Every step a retry saves reads back as what it is: the guard before the checkout still as
/// its expectation, every other step (the stash, the checkout, the carried files) as Git.
#[test]
fn every_retried_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let mut b = blocked(Blockers {
        changed: vec!["a.rs".into(), "gone.rs".into()],
        ..Default::default()
    });
    b.ops = ops(&[
        &["\0expect", "refs/heads/develop", "c1"],
        &["checkout", "--no-overwrite-ignore", "develop", "--"],
    ]);
    let guard = "expect-ref refs/heads/develop c1";
    assert_eq!(read_back(&b.retry(Choice::Stash)), ["git", guard, "git"]);
    assert_eq!(read_back(&b.retry(Choice::Force)), [guard, "git"]);
    let carried = carry::Carried {
        saved: vec![carry::Saved {
            path: "\0expect".to_owned(),
            blob: "b1".to_owned(),
            mode: "100644".to_owned(),
        }],
        untrack: vec!["gone.rs".into()],
    };
    assert_eq!(
        read_back(&b.carry(&carried)),
        [guard, "git", "git", "git", "git", "git"]
    );
}

/// Refused while another dialog is open, the checkout's failure is explained like any other.
#[test]
fn a_blocked_checkout_is_not_offered_over_another_dialog() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/blocked-late".into(), &ctx);
    let blocked = blocked(Blockers::default());
    tab.last_op = Some(crate::repo::PendingOp {
        label: blocked.label.clone(),
        ops: blocked.ops,
        refresh: crate::repo::Refresh::All,
        kind: OpKind::plain(),
        quiet: false,
    });
    tab.show_dialog(Dialog::ContentRecovery);
    assert!(!tab.offer_blocked_checkout(&blocked.label, BOTH));
    assert!(matches!(*tab.dialog, Some(Dialog::ContentRecovery)));
    tab.close_dialog();
    assert!(tab.offer_blocked_checkout(&blocked.label, BOTH));
    assert!(matches!(*tab.dialog, Some(Dialog::CheckoutBlocked(_))));
}
