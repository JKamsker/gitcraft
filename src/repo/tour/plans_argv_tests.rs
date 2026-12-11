//! The exact argv the tour's fixes save (#193). The expectations were taken from the producers
//! before they built typed steps, so building them typed changes no byte of a plan.
use super::*;

#[test]
fn the_tours_fixes_save_the_same_argv() {
    assert_eq!(install_lfs_hooks(), ops(&[&["lfs", "install", "--local"]]));
    assert_eq!(
        init_submodules(),
        ops(&[&["submodule", "update", "--init", "--recursive"]])
    );
}
