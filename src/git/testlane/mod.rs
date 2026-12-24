//! Tests run over history: results stored by tree in git notes as git-test stores them, the
//! scratch worktrees they run in, and a runner that tests many commits at once.

#[cfg(test)]
pub(crate) mod fixture;
mod notes;
mod runner;
mod scratch;
mod staged;
pub use staged::AllowedGenerators;
#[cfg(test)]
pub(crate) use staged::StagedKey;
pub(crate) use staged::{
    Definitions, GENERATORS_FILE, GeneratedFile, Generator, GeneratorCheck, GeneratorOutcome,
    GeneratorReport, StagedResult, allow_generators, check_generators, generated_diff,
    generators_allowed, generators_current, read_generators, staged_fingerprint, test_staged,
    tree_with_generated,
};
#[cfg(test)]
mod tests;

pub use notes::*;
pub use runner::*;
pub use scratch::*;
