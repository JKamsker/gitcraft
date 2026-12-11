//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::surgery::SurgeryAct;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "Distribute staged fixes…".into(),
        "absorb".into(),
        Action::Surgery(SurgeryAct::OpenAbsorb),
    )]
}
