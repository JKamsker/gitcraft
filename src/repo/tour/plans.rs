//! What the tour's fixes for a repository's needs run.

use super::ops;

/// Installing Git LFS's hooks in this repository only.
pub(super) fn install_lfs_hooks() -> Vec<Vec<String>> {
    ops(&[&["lfs", "install", "--local"]])
}

/// Checking out every submodule, nested ones too, at the commit the superproject records.
pub(super) fn init_submodules() -> Vec<Vec<String>> {
    ops(&[&["submodule", "update", "--init", "--recursive"]])
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
