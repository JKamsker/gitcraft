//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::bakeoff::BakeAct;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "Bake-off: compare attempts…".into(),
        "agent".into(),
        Action::Bake(BakeAct::OpenPicker),
    )]
}
