//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::actions::PaletteContribution;
use crate::repo::hotfix::HotfixAct;
use crate::repo::{Action, RepoTab};

impl RepoTab {
    /// Finishing the hotfix, on a hotfix branch.
    pub(in crate::repo) fn hotfix_palette_item(&self) -> Option<PaletteContribution> {
        self.refs
            .current
            .as_deref()
            .is_some_and(|b| b.starts_with(&self.hotfix_prefix()))
            .then(|| {
                (
                    "Finish hotfix…".into(),
                    "release".into(),
                    Action::Hotfix(HotfixAct::OpenFinish),
                )
            })
    }
}
