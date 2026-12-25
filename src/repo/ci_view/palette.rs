//! Command-palette contributions owned by this feature, composed by `RepoTab::command_items` (the
//! position shown) and `RepoTab::additional_palette_items`.
use crate::repo::actions::PaletteContribution;
use crate::repo::{Action, RepoTab};

impl RepoTab {
    /// The builds of HEAD, when there is a HEAD and a forge that reports builds for it.
    pub(in crate::repo) fn ci_palette_item(&self) -> Option<PaletteContribution> {
        (!self.refs.head.is_empty() && self.ci_project().is_some()).then(|| {
            (
                "Show CI for HEAD".into(),
                "builds".into(),
                Action::OpenCi {
                    sha: self.refs.head.clone(),
                    run: None,
                },
            )
        })
    }
}
