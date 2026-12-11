//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::package::PackageAct;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "What a package will publish".into(),
        "cargo / npm".into(),
        Action::Package(PackageAct::Open),
    )]
}
