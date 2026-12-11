//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::doctor::Section;

/// The doctor itself, opened at its first section.
pub(in crate::repo) fn open() -> [PaletteContribution; 1] {
    [(
        "Repository doctor".into(),
        "doctor".into(),
        Action::OpenDoctor(Section::ALL[0]),
    )]
}

/// One entry per section, later in the palette than [`open`].
pub(in crate::repo) fn sections() -> Vec<PaletteContribution> {
    Section::ALL
        .into_iter()
        .map(|section| {
            (
                format!("Doctor: {}", section.title()),
                "doctor".into(),
                Action::OpenDoctor(section),
            )
        })
        .collect()
}
