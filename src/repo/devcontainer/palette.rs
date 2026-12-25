//! Command-palette contributions owned by this feature, composed by `RepoTab::command_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "Worktree dev container…".into(),
        "environment".into(),
        Action::Devcontainer(super::Act::Open),
    )]
}
