//! One typed step of an `OperationPlan`, and the argv it encodes to: exactly what the
//! hand-written helper of its kind writes, so the saved format does not change (#193).
use super::*;
use crate::gerrit::{AMEND, CHECK};
use crate::git::repository_tools::tracking::APPLY;
use crate::push_preflight::{APPROVED, FIX};

/// One step a producer builds: a kind for every step `Plan::decode` reads, in the same
/// order as `Step` and `Precondition`, and the steps of producers not converted yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum OperationStep {
    /// `[EXPECT, name, tip]`: an empty `tip` is learned when the operation it undoes runs.
    ExpectRef { name: String, tip: String },
    /// `[EXPECT_SYMREF, name, target]`, then the worktree folder `directory` if there is one.
    ExpectSymref {
        name: String,
        target: String,
        directory: Option<String>,
    },
    /// `[EXPECT_TREE, revision, tree]`.
    ExpectTree { revision: String, tree: String },
    /// `[EXPECT_HTTPS_ROUTE, proof]`: the route binding's JSON.
    ExpectHttpsRoute(String),
    /// `[EXPECT_FOLD_SAFE, target]`.
    ExpectFoldSafe(String),
    /// `[EXPECT_FOLD_IGNORED, target]`.
    ExpectFoldIgnored(String),
    /// `[gerrit::CHECK, base, head]`.
    ExpectGerritStack { base: String, head: String },
    /// A fork guard as `forks::guard` builds it: `[MARK, json]` or `[CHECKOUT_MARK, json]`.
    /// Its markers stay private there, so the step is kept as that module wrote it.
    ExpectForkGuard(Vec<String>),
    /// `[TRY, note, args..]`.
    Try { note: String, args: Vec<String> },
    /// `[APPROVED, id]`, then its evidence `["-c", "gitcraft.commandSource=…"]` if bound.
    ReviewedPush {
        id: String,
        evidence: Option<Vec<String>>,
    },
    /// `[FIX, id, fix]`.
    PreflightFix { id: String, fix: String },
    /// `[AMEND, args..]`.
    GerritAmend(Vec<String>),
    /// `[APPLY, json]`.
    TrackingApply(String),
    /// A Git command: its argv, which starts with a Git word.
    Git(Vec<String>),
    /// A step a producer that builds no typed steps yet encoded, kept as it is.
    Encoded(Vec<String>),
}

/// `marker`, then `operands`.
fn marked<S: AsRef<str>>(marker: &str, operands: &[S]) -> Vec<String> {
    std::iter::once(marker)
        .chain(operands.iter().map(AsRef::as_ref))
        .map(str::to_owned)
        .collect()
}

impl OperationStep {
    pub(super) fn encode(&self) -> Vec<String> {
        match self {
            Self::ExpectRef { name, tip } => marked(EXPECT, &[name, tip]),
            Self::ExpectSymref {
                name,
                target,
                directory,
            } => {
                let mut step = marked(EXPECT_SYMREF, &[name, target]);
                step.extend(directory.clone());
                step
            }
            Self::ExpectTree { revision, tree } => marked(EXPECT_TREE, &[revision, tree]),
            Self::ExpectHttpsRoute(proof) => marked(EXPECT_HTTPS_ROUTE, &[proof]),
            Self::ExpectFoldSafe(target) => marked(EXPECT_FOLD_SAFE, &[target]),
            Self::ExpectFoldIgnored(target) => marked(EXPECT_FOLD_IGNORED, &[target]),
            Self::ExpectGerritStack { base, head } => marked(CHECK, &[base, head]),
            Self::Try { note, args } => {
                let mut step = marked(TRY, &[note]);
                step.extend(args.iter().cloned());
                step
            }
            Self::ReviewedPush { id, evidence } => {
                let mut step = marked(APPROVED, &[id]);
                step.extend(evidence.iter().flatten().cloned());
                step
            }
            Self::PreflightFix { id, fix } => marked(FIX, &[id, fix]),
            Self::GerritAmend(args) => marked(AMEND, args),
            Self::TrackingApply(json) => marked(APPLY, &[json]),
            Self::ExpectForkGuard(argv) | Self::Git(argv) | Self::Encoded(argv) => argv.clone(),
        }
    }

    /// What `Plan::decode` must read back from `encode`.
    #[cfg(test)]
    pub(super) fn view(&self) -> Step<'_> {
        let expect = Step::Expectation;
        match self {
            Self::ExpectRef { name, tip } => expect(Precondition::Ref { name, tip }),
            Self::ExpectSymref {
                name,
                target,
                directory,
            } => expect(Precondition::Symref {
                name,
                target,
                directory: directory.as_deref(),
            }),
            Self::ExpectTree { revision, tree } => expect(Precondition::Tree { revision, tree }),
            Self::ExpectHttpsRoute(proof) => expect(Precondition::HttpsRoute(proof)),
            Self::ExpectFoldSafe(target) => expect(Precondition::FoldSafe(target)),
            Self::ExpectFoldIgnored(target) => expect(Precondition::FoldIgnored(target)),
            Self::ExpectGerritStack { base, head } => {
                expect(Precondition::GerritStack { base, head })
            }
            Self::ExpectForkGuard(argv) => match crate::repo::forks::guard::guard_of(argv) {
                Some((false, [json])) => expect(Precondition::ForkDestination(json)),
                Some((true, [json])) => expect(Precondition::ForkCheckout(json)),
                _ => super::super::decode::step(argv),
            },
            Self::Try { note, args } => Step::Try { note, args },
            Self::ReviewedPush { id, evidence } => Step::ReviewedPush {
                id,
                evidence: evidence.as_deref(),
            },
            Self::PreflightFix { id, fix } => Step::PreflightFix { id, fix },
            Self::GerritAmend(args) => Step::GerritAmend { args },
            Self::TrackingApply(json) => Step::TrackingApply { json },
            Self::Git(_) => Step::Git,
            Self::Encoded(argv) => super::super::decode::step(argv),
        }
    }
}
