//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;

pub(in crate::repo) fn items() -> [PaletteContribution; 2] {
    [
        (
            "Export Git bundle…".into(),
            "offline backup".into(),
            Action::OpenBundleExport,
        ),
        (
            "Inspect local Git bundle…".into(),
            "offline exchange".into(),
            Action::OpenBundleInspect,
        ),
    ]
}
