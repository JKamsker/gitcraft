//! Command-palette contributions owned by this feature, composed by `RepoTab::command_items` (the
//! position shown) and `RepoTab::additional_palette_items`.
use crate::repo::actions::PaletteContribution;
use crate::repo::lfs_storage::StorageAct;
use crate::repo::{Action, Refresh};

/// Downloading LFS files, in a repository that uses LFS; the locks' entry follows.
pub(in crate::repo) fn transfers(lfs: bool) -> Vec<PaletteContribution> {
    if !lfs {
        return Vec::new();
    }
    [
        ("LFS: Fetch", ["lfs", "fetch"]),
        ("LFS: Pull", ["lfs", "pull"]),
    ]
    .into_iter()
    .map(|(label, args)| {
        (
            label.into(),
            "remote".into(),
            Action::Ops {
                label: label.into(),
                ops: crate::repo::operations::git_op(&args),
                refresh: Refresh::All,
            },
        )
    })
    .collect()
}

/// The LFS storage panel, in a repository that uses LFS.
pub(in crate::repo) fn panel(lfs: bool) -> Option<PaletteContribution> {
    lfs.then(|| {
        (
            "LFS: Storage…".into(),
            "remote".into(),
            Action::LfsStorage(StorageAct::OpenPanel),
        )
    })
}
