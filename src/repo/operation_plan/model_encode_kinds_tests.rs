//! Every step kind `Plan::decode` reads has a builder method (#193). `samples` builds each with
//! operands that are empty, look like markers or are not ASCII (`model_encode_tests` checks that
//! they decode as themselves, alone and in any sequence), and the parity tests check that each
//! encodes to exactly what its hand-written helper, or its producer's hand-built argv, writes.
use super::*;
use crate::gerrit::{AMEND, CHECK};
use crate::git::repository_tools::tracking::APPLY;
use crate::push_preflight::{APPROVED, FIX};
use crate::repo::forks::guard::guard_of;

const SOURCE: &str = "gitcraft.commandSource=ü";

fn evidence(binding: &str) -> Vec<String> {
    vec!["-c".to_owned(), binding.to_owned()]
}

/// A fork guard as `forks::guard` writes it (`Destination::step`, `CheckoutDestination::step`):
/// its markers are private there, so this checks them against its own reader, `guard_of`.
fn fork_guard(checkout: bool, json: &str) -> Vec<String> {
    let mark = if checkout {
        "\0fork-checkout"
    } else {
        "\0fork-destination"
    };
    let step = vec![mark.to_owned(), json.to_owned()];
    assert_eq!(guard_of(&step), Some((checkout, &step[1..])));
    step
}

/// One plan per new kind of step and per edge of its operands.
pub(super) fn samples() -> Vec<OperationPlan> {
    let plan = OperationPlan::default;
    let bound = evidence(SOURCE);
    let bare = evidence("gitcraft.commandSource=");
    vec![
        plan().expect_symref("HEAD", "refs/heads/main"),
        plan().expect_symref("HEAD", ""),
        plan().expect_symref(EXPECT_SYMREF, TRY),
        plan().expect_symref_in("/wt/ü", "HEAD", "refs/heads/日本"),
        plan().expect_symref_in("", "", ""),
        plan().expect_symref_in(EXPECT, "HEAD", EXPECT_TREE),
        plan().expect_tree("stash@{0}^2", "tree"),
        plan().expect_tree("", ""),
        plan().expect_tree(EXPECT_TREE, "ü"),
        plan().expect_https_route(r#"{"args":["push"],"routes":[],"configuration":""}"#),
        plan().expect_https_route(""),
        plan().expect_https_route(EXPECT_HTTPS_ROUTE),
        plan().expect_fold_safe("c1").expect_fold_ignored("c1"),
        plan().expect_fold_safe("").expect_fold_ignored(""),
        plan()
            .expect_fold_safe(EXPECT_FOLD_IGNORED)
            .expect_fold_ignored("ü"),
        plan().expect_gerrit_stack("base", "head"),
        plan().expect_gerrit_stack("", ""),
        plan().expect_gerrit_stack(CHECK, AMEND),
        plan().expect_fork_guard(fork_guard(
            false,
            r#"{"name":"fork-ü","fetch":[],"push":[]}"#,
        )),
        plan().expect_fork_guard(fork_guard(false, "")),
        plan().expect_fork_guard(fork_guard(true, r#"{"name":"日本"}"#)),
        plan().expect_fork_guard(fork_guard(true, "\0fork-destination")),
        plan().try_git(&["fetch", "origin", "main"], "Couldn't fetch main"),
        plan().try_git::<&str>(&[], ""),
        plan().try_git(&["mv", "--", TRY, "ü"], EXPECT),
        plan().reviewed_push("1", None),
        plan().reviewed_push("", None),
        plan().reviewed_push(APPROVED, Some(&bound)),
        plan().reviewed_push("7", Some(&bare)),
        plan().preflight_fix("1", "author"),
        plan().preflight_fix("", ""),
        plan().preflight_fix(FIX, "ü"),
        plan().gerrit_amend(&["commit", "--amend", "-m", "Fix ü"]),
        plan().gerrit_amend::<&str>(&[]),
        plan().gerrit_amend(&[AMEND, ""]),
        plan().tracking_apply(r#"{"branch":"topic-ü"}"#),
        plan().tracking_apply(""),
        plan().tracking_apply(APPLY),
    ]
}

/// `built` encodes to `by_hand`, one step each.
fn assert_writes(built: OperationPlan, by_hand: Vec<Vec<String>>) {
    assert_eq!(built.encode(), by_hand);
}

#[test]
fn expectations_write_the_argv_of_their_helpers() {
    for (name, target, dir) in [
        ("HEAD", "refs/heads/ü", "/wt"),
        ("", "", ""),
        (EXPECT, TRY, "\0"),
    ] {
        let plan = OperationPlan::default;
        assert_writes(
            plan().expect_symref(name, target),
            vec![expect_symref(name, target)],
        );
        assert_writes(
            plan().expect_symref_in(dir, name, target),
            vec![expect_symref_in(dir, name, target)],
        );
        assert_writes(
            plan().expect_tree(name, target),
            vec![expect_tree(name, target)],
        );
    }
}

#[test]
fn a_tried_step_writes_the_argv_of_try_step() {
    for (args, says) in [
        (&["fetch", "origin", "main"][..], "Couldn't fetch main"),
        (&[][..], ""),
        (&["mv", "--", EXPECT, "日本"][..], TRY),
    ] {
        assert_writes(
            OperationPlan::default().try_git(args, says),
            vec![try_step(args, says)],
        );
    }
}

/// The kinds without a helper: each producer builds the argv by hand, as written here.
#[test]
fn marker_steps_write_the_argv_their_producers_build() {
    let plan = OperationPlan::default;
    for operand in ["c1", "", EXPECT, "ü"] {
        let json = operand.to_owned();
        // `credentials.rs` (sign-in retry) and the route tests.
        assert_writes(
            plan().expect_https_route(operand),
            vec![vec![EXPECT_HTTPS_ROUTE.into(), json.clone()]],
        );
        // `fold/plan.rs`: around the fixup commit.
        assert_writes(
            plan()
                .expect_fold_safe(operand)
                .expect_fold_ignored(operand),
            vec![
                vec![EXPECT_FOLD_SAFE.into(), json.clone()],
                vec![EXPECT_FOLD_IGNORED.into(), json.clone()],
            ],
        );
        // `repo::gerrit::review_ops`.
        assert_writes(
            plan().expect_gerrit_stack(operand, "head"),
            vec![vec![CHECK.to_owned(), json.clone(), "head".to_owned()]],
        );
        // `tracking::step`.
        assert_writes(
            plan().tracking_apply(operand),
            vec![vec![APPLY.into(), json.clone()]],
        );
        // `push_preflight::register`, then `echo_push::bind_step` with a command source's
        // `bind(&[])`, and the fix confirmation in `repo/push_preflight.rs`.
        let mut registered: Vec<String> = vec![APPROVED.into(), operand.to_string()];
        assert_writes(
            plan().reviewed_push(operand, None),
            vec![registered.clone()],
        );
        let marker = evidence(SOURCE);
        assert_writes(
            plan().reviewed_push(operand, Some(&marker)),
            vec![[registered.clone(), marker].concat()],
        );
        registered[0] = FIX.into();
        registered.push("author".into());
        assert_writes(plan().preflight_fix(operand, "author"), vec![registered]);
    }
}

#[test]
fn a_gerrit_amendment_writes_the_commit_its_producers_mark() {
    // `CommitEditor` and `rewrite.rs` insert the marker before the `commit --amend` argv.
    for message in ["Fix", "", EXPECT, "日本"] {
        let mut commit: Vec<String> = ["commit", "--amend", "-m", message]
            .map(str::to_owned)
            .to_vec();
        let built = OperationPlan::default().gerrit_amend(&commit);
        commit.insert(0, AMEND.to_owned());
        assert_writes(built, vec![commit]);
    }
}

#[test]
fn a_fork_guard_writes_the_step_forks_guard_built() {
    for step in [
        fork_guard(false, "{}"),
        fork_guard(true, ""),
        fork_guard(true, "ü"),
    ] {
        let built = OperationPlan::default().expect_fork_guard(step.clone());
        assert_eq!(built.encode(), [step]);
    }
}

#[cfg(debug_assertions)]
#[test]
#[should_panic]
fn a_tried_step_never_starts_with_a_marker() {
    let _ = OperationPlan::default().try_git(&[EXPECT, "HEAD", "tip"], "note");
}

#[cfg(debug_assertions)]
#[test]
#[should_panic]
fn reviewed_push_evidence_is_only_a_command_source() {
    let _ = OperationPlan::default().reviewed_push("1", Some(&evidence("user.name=x")));
}

#[cfg(debug_assertions)]
#[test]
#[should_panic]
fn a_fork_guard_is_only_a_step_forks_guard_reads() {
    let mut step = fork_guard(false, "{}");
    step.push("extra".to_owned());
    let _ = OperationPlan::default().expect_fork_guard(step);
}
