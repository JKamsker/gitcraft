//! What the typed questions about a saved step answer, for every step a producer saves (#193).
use super::sentinel_inventory::{INVENTORY, Role};
use super::*;
use crate::gerrit::CHECK;

fn step(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn every_saved_step_answers_as_its_inventory_row_says() {
    for sentinel in INVENTORY.iter().filter(|s| s.role == Role::Step) {
        let (name, op) = (sentinel.constant, sentinel.sample_step());
        let checks = sentinel.decodes.starts_with("Expectation::");
        assert_eq!(is_expectation(&op), checks, "{name}");
        assert!(is_internal(&op), "{name}");
        assert_eq!(is_reviewed_push(&op), name == "APPROVED", "{name}");
        assert_eq!(gerrit_amend_args(&op).is_some(), name == "AMEND", "{name}");
        assert_eq!(is_gerrit_check(&op), name == "CHECK", "{name}");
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

/// However many operands follow a marker, the answers are those of the first-word comparisons they
/// replaced; only a well-formed sign-in route proof, which has no NUL, is internal now and was
/// not then.
#[test]
fn the_answers_are_those_of_the_comparisons_they_replaced() {
    for sentinel in INVENTORY.iter().filter(|s| s.role == Role::Step) {
        for operands in 0..=5 {
            let op = step(&[&[sentinel.value][..], &vec!["x"; operands]].concat());
            let first = op.first().map_or("", String::as_str);
            let named = (sentinel.constant, operands);
            let route = first == EXPECT_HTTPS_ROUTE && operands == 1;
            assert_eq!(
                is_internal(&op),
                first.starts_with('\0') || route,
                "{named:?}"
            );
            let approved = first == crate::push_preflight::APPROVED;
            assert_eq!(is_reviewed_push(&op), approved, "{named:?}");
            assert_eq!(is_gerrit_check(&op), first == CHECK, "{named:?}");
            let amend = (first == crate::gerrit::AMEND).then(|| &op[1..]);
            assert_eq!(gerrit_amend_args(&op), amend, "{named:?}");
        }
    }
}

#[test]
fn malformed_and_unknown_markers_are_internal_but_check_nothing() {
    for words in [&[EXPECT, "HEAD"][..], &[TRY], &["\0unknown", "push"]] {
        let op = step(words);
        assert!(is_internal(&op) && !is_expectation(&op), "{op:?}");
    }
}

/// Git runs it, and refuses it, so preflight and the agent must not hide it.
#[test]
fn a_malformed_route_proof_is_judged_and_shown_as_a_command() {
    for words in [
        &[EXPECT_HTTPS_ROUTE][..],
        &[EXPECT_HTTPS_ROUTE, "{}", "push"],
    ] {
        let op = step(words);
        assert!(!is_internal(&op) && !is_expectation(&op), "{op:?}");
    }
}

#[test]
fn the_gerrit_words_are_those_after_the_marker() {
    let words = ["commit", "--amend", "-m", "x"];
    let amend = OperationPlan::default().gerrit_amend(&words).encode();
    assert_eq!(gerrit_amend_args(&amend[0]), Some(&step(&words)[..]));
}
