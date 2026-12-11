//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::conflict::rerere::{Rerere, RerereAct};

/// Turning rerere on or off, once whether it is on has been read.
pub(in crate::repo) fn items(rerere: &Rerere) -> Option<PaletteContribution> {
    rerere.enabled().map(|on| {
        (
            if on {
                "Stop remembering conflict resolutions (rerere)"
            } else {
                "Remember conflict resolutions (rerere)"
            }
            .into(),
            "conflicts".into(),
            Action::Rerere(RerereAct::SetEnabled(!on)),
        )
    })
}
