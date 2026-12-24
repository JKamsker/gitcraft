//! What the typed questions about a saved step answer, for every step a producer saves (#193).
use super::sentinel_inventory::{INVENTORY, Role};
use super::*;

fn step(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// The answers agree with the inventory, and with the first-word comparisons they replaced.
#[test]
fn every_saved_step_answers_as_its_inventory_row_says() {
    for sentinel in INVENTORY.iter().filter(|s| s.role == Role::Step) {
        let (name, op) = (sentinel.constant, sentinel.sample_step());
        let checks = sentinel.decodes.starts_with("Expectation::");
        assert_eq!(is_expectation(&op), checks, "{name}");
        assert!(is_internal(&op), "{name}");
        assert_eq!(is_reviewed_push(&op), name == "APPROVED", "{name}");
        assert_eq!(gerrit_amend_args(&op).is_some(), name == "AMEND", "{name}");
        assert_eq!(gerrit_base(&[op]).is_some(), name == "CHECK", "{name}");
    }
    for git in [
        &["push", "origin"][..],
        &["commit", "\0fork-pushed-tip"],
        &[],
    ] {
        let op = step(git);
        assert!(!is_internal(&op) && !is_expectation(&op) && !is_reviewed_push(&op));
    }
}

#[test]
fn a_reviewed_push_is_one_however_malformed_but_only_an_unbound_one_can_be_bound() {
    let approved = crate::push_preflight::APPROVED;
    let source = "gitcraft.commandSource=x";
    for (op, unbound) in [
        (step(&[approved, "7"]), Some("7")),
        (step(&[approved, "7", "-c", source]), None),
        (step(&[approved]), None),
        (step(&[approved, "7", "-c", "a=b"]), None),
    ] {
        assert!(is_reviewed_push(&op) && reaches_a_remote(&op), "{op:?}");
        assert_eq!(unbound_review(&op), unbound, "{op:?}");
    }
}

#[test]
fn malformed_and_unknown_markers_are_internal_but_check_nothing() {
    for words in [
        &[EXPECT, "HEAD"][..],
        &[TRY],
        &["\0unknown", "push"],
        &[EXPECT_HTTPS_ROUTE],
    ] {
        let op = step(words);
        assert!(is_internal(&op) && !is_expectation(&op), "{op:?}");
    }
}

#[test]
fn the_gerrit_words_are_those_after_the_marker() {
    let words = ["commit", "--amend", "-m", "x"];
    let amend = OperationPlan::default().gerrit_amend(&words).encode();
    assert_eq!(gerrit_amend_args(&amend[0]), Some(&step(&words)[..]));
    let review = OperationPlan::default()
        .git(&["fetch"])
        .expect_gerrit_stack("base", "head")
        .encode();
    assert_eq!(gerrit_base(&review), Some("base"));
}
