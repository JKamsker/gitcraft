use super::*;
use crate::repo::toolbar::reveal_label;

/// A feature contributes an intent with its displayed label and searchable hint.
pub(crate) type PaletteContribution = (String, String, Action);

impl RepoTab {
    /// What the command palette offers for this repository, after its fixed commands.
    ///
    /// Each line is one named position: a feature's own `palette` contributor (or, for the
    /// coordinator's commands, a function below), in the palette's order. A feature decides
    /// whether its entries apply from the inputs passed here; a new entry goes in its
    /// feature's `palette.rs` and gets a line here where it belongs.
    pub(crate) fn additional_palette_items(&self, ctx: &egui::Context) -> Vec<PaletteContribution> {
        let mut items = Vec::new();
        items.extend(crate::repo::diff::palette::dvc());
        items.extend(crate::repo::file_comparison::palette::items());
        items.extend(crate::repo::diff::palette::coverage());
        items.extend(crate::repo::diff::palette::findings());
        items.extend(crate::repo::diff::palette::annotations());
        items.extend(crate::repo::push::palette::items(
            ctx,
            self.gerrit.is_some(),
        ));
        items.extend(recorded_work());
        items.extend(crate::repo::bundles::palette::items());
        items.extend(crate::repo::partial_stash::palette::snapshots());
        items.extend(crate::repo::surgery::palette::items());
        items.extend(crate::repo::timeline::palette::items(ctx));
        items.extend(crate::repo::partial_stash::palette::stash(ctx));
        items.extend(changes_and_search(ctx));
        items.extend(crate::repo::reflog::palette::items());
        items.push(crate::repo::terminals::toggle_palette_item(ctx));
        items.push(crate::repo::offline::palette_item(
            crate::network::refused().is_some(),
        ));
        items.extend(crate::repo::activity::palette::items());
        items.push(crate::repo::terminals::new_palette_item());
        items.extend(reload_and_cleanup(ctx));
        items.extend(crate::repo::repository_tools::palette::items());
        items.extend(crate::repo::doctor::palette::open());
        items.extend(crate::repo::agents::palette::start());
        items.extend(crate::repo::bakeoff::palette::items());
        items.extend(crate::repo::agents::palette::worktree());
        items.extend(crate::repo::package::palette::items());
        items.extend(folder());
        items.extend(crate::repo::popout::palette_items());
        items.extend(crate::repo::doctor::palette::sections());
        items.extend(self.browser_palette_item());
        items.extend(self.versions_palette_item());
        items.extend(self.insights_palette_items());
        items.push(self.deploy_markers_palette_item());
        items.extend(self.task_context_palette_item());
        items.push(self.worktree_storage_palette_item());
        items.push(crate::repo::symbol_biography::navigate::palette());
        items.extend(crate::repo::owners::palette::items(&self.owners));
        items.extend(crate::repo::conflict::rerere::palette::items(&self.rerere));
        items.extend(self.decision_palette_items());
        items.extend(crate::repo::forks::palette::items(&self.forks));
        items.extend(crate::repo::keep_submodules::palette::items(
            &self.submodules,
        ));
        items.extend(crate::repo::unity::palette::items(&self.unity));
        items.extend(crate::repo::lfs_storage::palette::transfers(self.lfs));
        items.extend(crate::repo::lfs_locks::palette::items(self.lfs));
        items.extend(crate::repo::lfs_storage::palette::panel(self.lfs));
        items.extend(crate::repo::issue_work::palette::items());
        items.extend(self.ci_palette_item());
        items.extend(self.hotfix_palette_item());
        items.extend(crate::repo::release::palette::items(&self.refs.head));
        items.extend(self.new_refs(ctx));
        items.extend(self.bisect_palette_items());
        items.extend(self.parallel_palette_items());
        items.extend(self.test_palette_items());
        items.extend(self.rehearse_palette_items());
        items.extend(self.custom_palette_items());
        items
    }

    /// The repository's page on its forge, when it has one.
    pub(in crate::repo) fn browser_palette_item(&self) -> Option<PaletteContribution> {
        self.web_page().map(|url| {
            (
                "Open in browser".into(),
                "remote".into(),
                Action::OpenUrl(url),
            )
        })
    }

    /// Branching and tagging HEAD, when there is one.
    fn new_refs(&self, ctx: &egui::Context) -> Vec<PaletteContribution> {
        if self.refs.head.is_empty() {
            return Vec::new();
        }
        vec![
            (
                "Create branch".into(),
                label(ctx, Command::NewBranch),
                Action::Dialog(Dialog::create_branch(&self.refs.head, "HEAD")),
            ),
            (
                "Create tag".into(),
                "tag".into(),
                Action::Dialog(Dialog::tag(&self.refs.head, "HEAD", self.default_remote())),
            ),
        ]
    }
}

/// Records kept outside Git history: behaviour runs and linked copies of the project.
fn recorded_work() -> [PaletteContribution; 2] {
    [
        (
            "Behaviour timeline…".into(),
            "command output benchmark screenshot".into(),
            Action::OpenBehaviour,
        ),
        (
            "Linked project copies…".into(),
            "machines".into(),
            Action::OpenLinkedMachines,
        ),
    ]
}

fn changes_and_search(ctx: &egui::Context) -> [PaletteContribution; 3] {
    [
        (
            "Stage all changes".into(),
            label(ctx, Command::StageAll),
            Action::Key(Command::StageAll),
        ),
        (
            "Commit".into(),
            label(ctx, Command::Commit),
            Action::Key(Command::Commit),
        ),
        (
            "Search commits".into(),
            label(ctx, Command::Search),
            Action::ToggleSearch,
        ),
    ]
}

fn reload_and_cleanup(ctx: &egui::Context) -> [PaletteContribution; 3] {
    [
        ("Reload".into(), label(ctx, Command::Reload), Action::Reload),
        (
            "Select stale or merged branches…".into(),
            "branch".into(),
            Action::Cleanup(crate::repo::dialogs::CleanupAct::Branches),
        ),
        (
            "Clean up worktrees of merged branches…".into(),
            "worktree".into(),
            Action::Cleanup(crate::repo::dialogs::CleanupAct::Worktrees),
        ),
    ]
}

/// The repository's folder, in the file manager or the editor.
fn folder() -> [PaletteContribution; 2] {
    [
        (
            reveal_label().into(),
            "folder".into(),
            Action::OpenPath(PathBuf::new()),
        ),
        (
            "Open in editor".into(),
            "folder".into(),
            Action::OpenInEditor(PathBuf::new()),
        ),
    ]
}

#[cfg(test)]
#[path = "palette_contexts.rs"]
mod palette_contexts;
#[cfg(test)]
#[path = "palette_contracts.rs"]
mod palette_contracts;
#[cfg(test)]
#[path = "palette_gates.rs"]
mod palette_gates;

#[cfg(test)]
#[path = "palette_shortcuts.rs"]
mod palette_shortcuts;
#[cfg(test)]
#[path = "palette_snapshot.rs"]
mod palette_snapshot;
