//! `OperationPlan` against the rest of the app (#193): every step kind the sentinel inventory
//! documents can be built, and the builder writes what producers outside `repo::operations`
//! write. (`check_plan.py` compiles the builder's own tests without the app; these need it.)
use super::*;
use crate::repo::operations::sentinel_inventory::{INVENTORY, classify_all};
use std::collections::BTreeSet;

/// A fork guard as `forks::guard` writes it; `guard_of` must read it back.
fn fork_guard(checkout: bool, json: &str) -> Vec<String> {
    let mark = if checkout {
        "\0fork-checkout"
    } else {
        "\0fork-destination"
    };
    let step = vec![mark.to_owned(), json.to_owned()];
    assert_eq!(
        crate::repo::forks::guard::guard_of(&step),
        Some((checkout, &step[1..]))
    );
    step
}

const SHA: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";

/// One step of every kind the builder has.
fn every_kind() -> OperationPlan {
    let source = ["-c".to_owned(), "gitcraft.commandSource=1".to_owned()];
    OperationPlan::default()
        .expect_ref_at("refs/heads/main", SHA)
        .expect_ref("refs/stash")
        .expect_symref("HEAD", "refs/heads/main")
        .expect_symref_in("/wt", "HEAD", "")
        .expect_tree("stash@{0}^2", SHA)
        .expect_https_route("{}")
        .expect_fold_safe(SHA)
        .expect_fold_ignored(SHA)
        .expect_gerrit_stack(SHA, HEAD)
        .expect_fork_guard(fork_guard(false, "{}"))
        .expect_fork_guard(fork_guard(true, "{}"))
        .try_git(&["fetch"], "offline")
        .reviewed_push("1", None)
        .reviewed_push("1", Some(&source))
        .preflight_fix("1", "author")
        .gerrit_amend(&["commit", "--amend"])
        .tracking_apply("{}")
        .git(&["fetch"])
}

#[test]
fn every_documented_step_kind_has_a_builder_method() {
    let built: BTreeSet<_> = classify_all(&every_kind().encode()).into_iter().collect();
    let documented: BTreeSet<_> = INVENTORY
        .iter()
        .map(|sentinel| sentinel.decodes)
        .filter(|kind| !kind.is_empty())
        .collect();
    assert_eq!(
        built, documented,
        "each step kind in the sentinel inventory needs an OperationPlan method that builds it"
    );
}

#[test]
fn a_gerrit_stack_check_writes_what_review_ops_writes() -> Result<(), String> {
    let by_hand = crate::repo::gerrit::review_ops("origin", "main", "", HEAD, SHA)?;
    let built = OperationPlan::default()
        .expect_gerrit_stack(SHA, HEAD)
        .git(&by_hand[1]);
    assert_eq!(built.encode(), by_hand);
    Ok(())
}
