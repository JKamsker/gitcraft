//! `OperationPlan` encoding (#193): `Plan::decode` reads every encoded step back as the step it
//! was built from, at its own index, and the argv is what the hand-written helpers produce.
use super::*;

/// `plan` decodes back to the steps it was built from: same count, indices, argv and kinds.
fn assert_round_trip(plan: &OperationPlan) {
    let argv = plan.encode();
    let decoded = Plan::decode(&argv);
    let steps: Vec<_> = decoded.steps().collect();
    assert_eq!(steps.len(), plan.steps.len(), "{argv:?}");
    for (index, (step, built)) in steps.iter().zip(&plan.steps).enumerate() {
        assert_eq!(step.index, index);
        assert_eq!(step.argv, built.encode());
        assert_eq!(step.kind, built.view(), "{argv:?}");
    }
}

/// One plan per kind of step, with operands that look like markers, are empty or not ASCII.
fn samples() -> Vec<OperationPlan> {
    let plan = OperationPlan::default;
    vec![
        plan().expect_ref_at("refs/heads/ü", "tip"),
        plan().expect_ref_at("HEAD", EXPECT),
        plan().expect_ref("refs/stash"),
        plan().expect_ref(""),
        plan().git(&["branch", "-D", "--", "x"]),
        plan().git(&[String::from("push"), TRY.to_owned(), String::new()]),
        plan().git::<&str>(&[]),
        plan().encoded(ops(&[&[TRY, "offline", "fetch"], &[EXPECT, "HEAD"]])),
        plan().encoded(ops(&[
            &[EXPECT_SYMREF, "HEAD", "refs/heads/main", "/wt"],
            &[],
        ])),
        plan().encoded(ops(&[&["\0parked:x"], &["fetch"]])),
        // As the branch dialogs build them: undoing a branch made from a checkout named like a
        // marker, and a rename with the stack's config steps passed through.
        plan()
            .expect_ref_at("refs/heads/-x", "c1")
            .git(&["checkout", EXPECT, "--"])
            .git(&["branch", "-D", "--", "-x"]),
        plan().git(&["branch", "-m", "a", "b"]).encoded(ops(&[&[
            "config",
            "--local",
            "--replace-all",
            "branch.c.gitcraft-parent",
            "b",
        ]])),
    ]
    .into_iter()
    .chain(super::kinds_tests::samples())
    .collect()
}

#[test]
fn every_built_step_decodes_as_itself() {
    for plan in samples() {
        assert_round_trip(&plan);
    }
}

#[test]
fn built_steps_keep_their_order_and_indices_in_any_sequence() {
    for first in samples() {
        for second in samples() {
            let plan = first.clone().then(second).then(first.clone());
            assert_round_trip(&plan);
        }
    }
}

#[test]
fn encoding_writes_the_argv_of_the_hand_written_helpers() {
    let plan = OperationPlan::default()
        .expect_ref_at("refs/heads/x", "tip")
        .expect_ref("refs/heads/x")
        .git(&["branch", "-D", "--", "x"])
        .encoded(vec![try_step(&["fetch"], "offline")]);
    let by_hand = [
        vec![
            expect_ref_at("refs/heads/x", "tip"),
            expect_ref("refs/heads/x"),
        ],
        ops(&[&["branch", "-D", "--", "x"]]),
        vec![try_step(&["fetch"], "offline")],
    ]
    .concat();
    assert_eq!(plan.encode(), by_hand);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic]
fn a_git_step_never_starts_with_a_marker() {
    let _ = OperationPlan::default().git(&[EXPECT, "HEAD", "tip"]);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic]
fn a_git_step_never_starts_with_the_marker_without_a_nul() {
    let _ = OperationPlan::default().git(&[EXPECT_HTTPS_ROUTE, "{}"]);
}
