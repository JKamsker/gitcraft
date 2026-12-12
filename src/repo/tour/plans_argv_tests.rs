//! The exact argv the tour's fixes save (#193). The expectations were taken from the producers
//! before they built typed steps, so building them typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

#[test]
fn the_tours_fixes_save_the_same_argv() {
    assert_eq!(install_lfs_hooks(), ops(&[&["lfs", "install", "--local"]]));
    assert_eq!(
        init_submodules(),
        ops(&[&["submodule", "update", "--init", "--recursive"]])
    );
}

/// Every step the tour's fixes save reads back as the Git step it was built as.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    assert_eq!(read_back(&install_lfs_hooks()), ["git"]);
    assert_eq!(read_back(&init_submodules()), ["git"]);
}
