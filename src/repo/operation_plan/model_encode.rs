//! `OperationPlan`: the typed steps a producer builds, encoded to the persisted argv (#193).
//! `Plan::decode` reads every encoded step back as the step it was built from, and the argv is
//! the one the producer wrote by hand before, so the saved format does not change.
use super::*;

#[path = "model_encode_step.rs"]
mod step;
use step::OperationStep;

/// An operation's steps, in the order they run. `encode` gives the argv to run and to save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::repo) struct OperationPlan {
    steps: Vec<OperationStep>,
}

impl OperationPlan {
    /// A step that runs nothing, but refuses the whole operation unless `name` is at `tip`.
    pub fn expect_ref_at(self, name: &str, tip: &str) -> Self {
        self.with(OperationStep::ExpectRef {
            name: name.to_owned(),
            tip: tip.to_owned(),
        })
    }

    /// [`Self::expect_ref_at`] where the operation it undoes leaves `name`: it learns where
    /// when that runs (see `expect_ref`).
    pub fn expect_ref(self, name: &str) -> Self {
        self.expect_ref_at(name, "")
    }

    /// A step that runs Git with `args`.
    pub fn git<S: AsRef<str>>(self, args: &[S]) -> Self {
        let argv = owned(args);
        debug_assert!(!starts_with_marker(&argv));
        self.with(OperationStep::Git(argv))
    }

    /// `steps` as a producer that builds no typed steps yet encoded them.
    pub fn encoded(mut self, steps: impl IntoIterator<Item = Vec<String>>) -> Self {
        self.steps
            .extend(steps.into_iter().map(OperationStep::Encoded));
        self
    }

    /// These steps, then those of `next`.
    pub fn then(mut self, next: OperationPlan) -> Self {
        self.steps.extend(next.steps);
        self
    }

    /// The argv of every step, in order: what runs, and what an undo journal saves.
    pub fn encode(&self) -> Vec<Vec<String>> {
        self.steps.iter().map(OperationStep::encode).collect()
    }

    fn with(mut self, step: OperationStep) -> Self {
        self.steps.push(step);
        self
    }
}

/// The step kinds whose producers still write them by hand. Each gains its first production
/// caller when its domain converts (#193), and the allowance goes once all have converted.
#[allow(dead_code)]
impl OperationPlan {
    /// A step that runs nothing, but refuses the whole operation unless the symbolic ref
    /// `name` points to the ref `target`, or is detached when `target` is empty (see
    /// `expect_symref`).
    pub fn expect_symref(self, name: &str, target: &str) -> Self {
        self.with(OperationStep::ExpectSymref {
            name: name.to_owned(),
            target: target.to_owned(),
            directory: None,
        })
    }

    /// [`Self::expect_symref`] in the worktree whose folder is `dir` (see `expect_symref_in`).
    pub fn expect_symref_in(self, dir: &str, name: &str, target: &str) -> Self {
        self.with(OperationStep::ExpectSymref {
            name: name.to_owned(),
            target: target.to_owned(),
            directory: Some(dir.to_owned()),
        })
    }

    /// A step that runs nothing, but refuses the whole operation unless the revision
    /// `revision` has the tree `tree` (see `expect_tree`).
    pub fn expect_tree(self, revision: &str, tree: &str) -> Self {
        self.with(OperationStep::ExpectTree {
            revision: revision.to_owned(),
            tree: tree.to_owned(),
        })
    }

    /// A step that runs nothing, but refuses the whole operation unless the HTTPS route is
    /// still the one `proof` (a route binding's JSON) recorded. A sign-in retry keeps it.
    pub fn expect_https_route(self, proof: &str) -> Self {
        self.with(OperationStep::ExpectHttpsRoute(proof.to_owned()))
    }

    /// A fold's check, before its fixup commit, that folding into `target` is still safe.
    pub fn expect_fold_safe(self, target: &str) -> Self {
        self.with(OperationStep::ExpectFoldSafe(target.to_owned()))
    }

    /// A fold's check, after its fixup commit, that its ignored files are as they were.
    pub fn expect_fold_ignored(self, target: &str) -> Self {
        self.with(OperationStep::ExpectFoldIgnored(target.to_owned()))
    }

    /// A step that runs nothing, but refuses the whole operation unless the stack
    /// `base..head` can still be sent for Gerrit review (see `gerrit::review_ops`).
    pub fn expect_gerrit_stack(self, base: &str, head: &str) -> Self {
        self.with(OperationStep::ExpectGerritStack {
            base: base.to_owned(),
            head: head.to_owned(),
        })
    }

    /// A fork action's guard that its remote is still `json`: a `forks::guard::Destination`
    /// as its `json` gives it.
    pub fn expect_fork_destination(self, json: &str) -> Self {
        self.with(OperationStep::ExpectForkDestination(json.to_owned()))
    }

    /// A fork checkout's guard: `json` is a `forks::guard::CheckoutDestination` as its `json`
    /// gives it.
    pub fn expect_fork_checkout(self, json: &str) -> Self {
        self.with(OperationStep::ExpectForkCheckout(json.to_owned()))
    }

    /// A step that runs Git with `args` unattended and does not stop the operation when it
    /// fails: the status says `says` then (see `try_step`).
    pub fn try_git<S: AsRef<str>>(self, args: &[S], says: &str) -> Self {
        let args = owned(args);
        debug_assert!(!starts_with_marker(&args));
        self.with(OperationStep::Try {
            note: says.to_owned(),
            args,
        })
    }

    /// The push that push preflight registered as `id` (`push_preflight::register`), with
    /// the command-source `evidence` (`["-c", "gitcraft.commandSource=…"]`) bound to it, if any.
    pub fn reviewed_push(self, id: &str, evidence: Option<&[String]>) -> Self {
        debug_assert!(evidence.is_none_or(
            |e| matches!(e, [c, b] if c == "-c" && b.starts_with("gitcraft.commandSource="))
        ));
        self.with(OperationStep::ReviewedPush {
            id: id.to_owned(),
            evidence: evidence.map(<[String]>::to_vec),
        })
    }

    /// The fix `fix` (`author`, `sign`, …) of the push preflight registered as `id`.
    pub fn preflight_fix(self, id: &str, fix: &str) -> Self {
        self.with(OperationStep::PreflightFix {
            id: id.to_owned(),
            fix: fix.to_owned(),
        })
    }

    /// The `commit --amend` argv `args` of a Gerrit change, which `gerrit::amend_args`
    /// validates and completes at dispatch.
    pub fn gerrit_amend<S: AsRef<str>>(self, args: &[S]) -> Self {
        self.with(OperationStep::GerritAmend(owned(args)))
    }

    /// The tracking change `json` (a `tracking` request), applied by gitcraft, not Git.
    pub fn tracking_apply(self, json: &str) -> Self {
        self.with(OperationStep::TrackingApply(json.to_owned()))
    }
}

fn owned<S: AsRef<str>>(args: &[S]) -> Vec<String> {
    args.iter().map(|arg| arg.as_ref().to_owned()).collect()
}

/// Whether Git argv would be read back as an internal step: its first word is a marker (NUL
/// first, or the one marker without a NUL).
fn starts_with_marker(argv: &[String]) -> bool {
    argv.first()
        .is_some_and(|word| word.starts_with('\0') || word == EXPECT_HTTPS_ROUTE)
}

#[cfg(test)]
#[path = "model_encode_kinds_tests.rs"]
mod kinds_tests;
#[cfg(test)]
#[path = "model_encode_tests.rs"]
mod tests;
