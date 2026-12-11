//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::unity::{UnityAct, UnityState};

/// Unity's set-up, in a Unity project.
pub(in crate::repo) fn items(unity: &UnityState) -> Option<PaletteContribution> {
    unity.project().map(|_| {
        (
            "Unity: Set-up…".into(),
            "settings".into(),
            Action::Unity(UnityAct::OpenPanel),
        )
    })
}
