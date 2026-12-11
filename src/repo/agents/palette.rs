//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::agents::AgentAct;

/// Starting a task; the bake-off's entry follows it.
pub(in crate::repo) fn start() -> [PaletteContribution; 1] {
    [(
        "Start agent task…".into(),
        "agent".into(),
        Action::Agent(AgentAct::OpenStart),
    )]
}

/// Preparing this worktree for agents.
pub(in crate::repo) fn worktree() -> [PaletteContribution; 2] {
    [
        (
            "Agent turns: save each turn in this worktree".into(),
            "agent".into(),
            Action::Agent(AgentAct::InstallHooks),
        ),
        (
            "Worktree setup…".into(),
            "agent".into(),
            Action::Agent(AgentAct::OpenRecipe),
        ),
    ]
}
