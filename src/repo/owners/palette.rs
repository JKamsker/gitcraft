//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::owners::{Owners, OwnersAct};

/// Checking the CODEOWNERS file, when the repository has one.
pub(in crate::repo) fn items(owners: &Owners) -> Option<PaletteContribution> {
    owners.file().map(|_| {
        (
            "Check CODEOWNERS".into(),
            "owners".into(),
            Action::Owners(OwnersAct::Check),
        )
    })
}
