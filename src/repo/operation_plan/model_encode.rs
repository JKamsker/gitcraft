//! `OperationPlan`: the typed steps a producer builds, encoded to the persisted argv (#193).
//! `Plan::decode` reads every encoded step back as the step it was built from, and the argv is
//! the one the producer wrote by hand before, so the saved format does not change.
use super::*;

/// One step a producer builds. Producers convert domain by domain, so this holds only the
/// kinds of step the converted ones build, and the steps of the others as they encoded them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum OperationStep {
    /// `[EXPECT, name, tip]`: an empty `tip` is learned when the operation it undoes runs.
    ExpectRef { name: String, tip: String },
    /// A Git command: its argv, which starts with a Git word.
    Git(Vec<String>),
    /// A step a producer that builds no typed steps yet encoded, kept as it is.
    Encoded(Vec<String>),
}

impl OperationStep {
    fn encode(&self) -> Vec<String> {
        match self {
            Self::ExpectRef { name, tip } => vec![EXPECT.to_owned(), name.clone(), tip.clone()],
            Self::Git(argv) | Self::Encoded(argv) => argv.clone(),
        }
    }

    /// What `Plan::decode` must read back from `encode`.
    #[cfg(test)]
    fn view(&self) -> Step<'_> {
        match self {
            Self::ExpectRef { name, tip } => Step::Expectation(Precondition::Ref { name, tip }),
            Self::Git(_) => Step::Git,
            Self::Encoded(argv) => super::decode::step(argv),
        }
    }
}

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
        let argv: Vec<String> = args.iter().map(|arg| arg.as_ref().to_owned()).collect();
        // A first word with a NUL would be read back as an internal marker, not as Git.
        debug_assert!(!argv.first().is_some_and(|word| word.starts_with('\0')));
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

#[cfg(test)]
#[path = "model_encode_tests.rs"]
mod tests;
