//! What the tour's fixes for a repository's needs run. The steps are typed (`OperationPlan`),
//! and saved as the argv they encode to.

use crate::repo::operations::OperationPlan;

/// Installing Git LFS's hooks in this repository only.
pub(super) fn install_lfs_hooks() -> Vec<Vec<String>> {
    OperationPlan::default()
        .git(&["lfs", "install", "--local"])
        .encode()
}

/// Checking out every submodule, nested ones too, at the commit the superproject records.
pub(super) fn init_submodules() -> Vec<Vec<String>> {
    OperationPlan::default()
        .git(&["submodule", "update", "--init", "--recursive"])
        .encode()
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
