//! What code outside the executor asks about a saved step, answered by the one reader
//! (`Plan::decode`), so that none of it compares internal markers by hand (#193).
use super::*;

/// Whether `op` is a step that runs nothing, only checks.
pub(in crate::repo) fn is_expectation(op: &[String]) -> bool {
    matches!(decode::step(op), Step::Expectation(_))
}

/// Whether `op` is a step gitcraft reads itself, well formed or not: never a Git command to show
/// or to judge as one. A route proof with the wrong operands is one ([`is_bare_route_proof`]).
pub(crate) fn is_internal(op: &[String]) -> bool {
    let step = decode::step(op);
    !matches!(step, Step::Git) && !is_bare_route_proof(&step)
}

/// Whether `kind` is a sign-in route proof with no operand, or too many. Its marker is an option, not a
/// NUL Git would refuse it for, so it is judged as the command it would run as.
pub(in crate::repo) fn is_bare_route_proof(kind: &Step<'_>) -> bool {
    matches!(kind, Step::Malformed(Malformed::Operands { marker, .. }) if *marker == EXPECT_HTTPS_ROUTE)
}

/// Whether `op` is a well-formed fork guard.
pub(in crate::repo) fn is_fork_guard(op: &[String]) -> bool {
    matches!(
        decode::step(op),
        Step::Expectation(Precondition::ForkDestination(_) | Precondition::ForkCheckout(_))
    )
}

/// Whether `op` is a push that push preflight reviewed, or was meant to be one: a malformed one
/// is refused when it runs, and until then counts as the push it stands for.
pub(in crate::repo) fn is_reviewed_push(op: &[String]) -> bool {
    match decode::step(op) {
        Step::ReviewedPush { .. } => true,
        Step::Malformed(Malformed::Operands { marker, .. }) => {
            marker == crate::push_preflight::APPROVED
        }
        _ => false,
    }
}

/// The preflight a reviewed push names, while no command source is bound to it yet.
pub(in crate::repo) fn unbound_review(op: &[String]) -> Option<&str> {
    match decode::step(op) {
        Step::ReviewedPush { id, evidence: None } => Some(id),
        _ => None,
    }
}

/// The `commit --amend` words of a Gerrit amend.
pub(in crate::repo) fn gerrit_amend_args(op: &[String]) -> Option<&[String]> {
    match decode::step(op) {
        Step::GerritAmend { args } => Some(args),
        _ => None,
    }
}

/// Whether `op` checks the stack a push sends for Gerrit review, or was meant to: a malformed one
/// stops its plan when it runs.
pub(crate) fn is_gerrit_check(op: &[String]) -> bool {
    match decode::step(op) {
        Step::Expectation(Precondition::GerritStack { .. }) => true,
        Step::Malformed(Malformed::Operands { marker, .. }) => marker == crate::gerrit::CHECK,
        _ => false,
    }
}
