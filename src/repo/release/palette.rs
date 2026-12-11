//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::release::ReleaseAct;

/// Cutting a release from HEAD, when there is one.
pub(in crate::repo) fn items(head: &str) -> Option<PaletteContribution> {
    (!head.is_empty()).then(|| {
        (
            "Cut release…".into(),
            "release".into(),
            Action::Release(ReleaseAct::Open(head.to_owned())),
        )
    })
}
