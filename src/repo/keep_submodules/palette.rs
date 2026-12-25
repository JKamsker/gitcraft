//! Command-palette contributions owned by this feature, composed by `RepoTab::command_items` (the
//! position shown) and `RepoTab::additional_palette_items`.
use crate::git::Submodule;
use crate::repo::actions::PaletteContribution;

/// Updating the submodules, when the repository has some.
pub(in crate::repo) fn items(submodules: &[Submodule]) -> Option<PaletteContribution> {
    (!submodules.is_empty()).then(|| {
        (
            "Update submodules".into(),
            "submodule".into(),
            super::update_all(),
        )
    })
}
