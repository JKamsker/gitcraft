//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "Activity: operations and their output".into(),
        "log".into(),
        Action::ToggleActivity,
    )]
}
