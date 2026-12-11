//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::forks::{ForkAct, Forks};

/// Removing the fork remotes nothing uses, when there are some.
pub(in crate::repo) fn items(forks: &Forks) -> Option<PaletteContribution> {
    let unused = forks.unused().len();
    (unused > 0).then(|| {
        (
            format!("Remove unused fork remotes ({unused})"),
            "remote".into(),
            Action::Fork(ForkAct::Tidy),
        )
    })
}
