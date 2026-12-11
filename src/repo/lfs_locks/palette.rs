//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::lfs_locks::LockAct;

/// The LFS locks panel, in a repository that uses LFS.
pub(in crate::repo) fn items(lfs: bool) -> Option<PaletteContribution> {
    lfs.then(|| {
        (
            "LFS: Locks…".into(),
            "remote".into(),
            Action::LfsLocks(LockAct::OpenPanel),
        )
    })
}
