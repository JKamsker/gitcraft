//! Branch checkout, worktree navigation, and integration choices.

use super::*;

/// Check out `b`, here or in a new worktree; or open the worktree it is checked out in.
impl RepoTab {
    pub(super) fn checkout_items(
        &self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
        b: &Branch,
        idle: bool,
    ) {
        if self.worktree_elsewhere(&b.name).is_none()
            && crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3406"))
                .icon("log-in")
                .enabled(idle)
                .refused(b.is_head.then_some(crate::i18n::text("repo-core-0796")))
                .show(ui)
                .clicked()
        {
            acts.push(Action::Checkout(b.name.clone()));
        }
        self.worktree_items(ui, acts, &b.name, false, idle);
    }

    /// The worktree other than this one that has the local branch `name` checked out.
    pub(in crate::repo) fn worktree_elsewhere(&self, name: &str) -> Option<&crate::git::Worktree> {
        self.worktrees
            .iter()
            .find(|w| !w.current && w.branch.as_deref() == Some(name))
    }

    /// The local branch `name` is: itself, or for a remote-tracking one (`remote`), the one
    /// checking it out makes or switches to.
    pub(in crate::repo) fn local_branch_of(&self, name: &str, remote: bool) -> String {
        if remote {
            let remotes: Vec<&str> = self.remotes.iter().map(|r| r.name.as_str()).collect();
            crate::repo::commands::local_name_of(name, &remotes)
        } else {
            name.to_owned()
        }
    }

    /// Open the worktree the branch `name` (remote-tracking for `remote`: its local branch) is
    /// checked out in, or check it out in a new worktree.
    pub(in crate::repo) fn worktree_items(
        &self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
        name: &str,
        remote: bool,
        idle: bool,
    ) {
        let local = self.local_branch_of(name, remote);
        if let Some(wt) = self.worktree_elsewhere(&local) {
            let label = if Settings::get(ui.ctx()).worktrees_in_same_tab {
                crate::i18n::text("repo-core-3404")
            } else {
                crate::i18n::text("repo-core-3405")
            };
            if crate::menu_item::MenuItem::new(label)
                .icon("folder-git-2")
                .show(ui)
                .clicked()
            {
                acts.push(Action::OpenWorktree(wt.path.clone()));
            }
            return;
        }
        let here = self.refs.current.as_deref() == Some(local.as_str());
        if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3407"))
            .icon("folder-git-2")
            .enabled(idle)
            .refused(here.then_some(crate::i18n::text("repo-core-0796")))
            .show(ui)
            .clicked()
        {
            acts.push(Action::Dialog(Dialog::add_worktree(
                &self.path,
                Some(name),
                &self.refs.head,
            )));
        }
    }
}

impl RepoTab {
    /// Fast-forward, merge, rebase and compare `current` with `b`.
    pub(super) fn integrate_items(
        &self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
        b: &Branch,
        current: &str,
        idle: bool,
    ) {
        if crate::menu_item::MenuItem::new(crate::i18n::message(
            "repo-core-0011",
            &[
                ("current", current.to_string().into()),
                ("name", b.name.to_string().into()),
            ],
        ))
        .icon("arrow-right")
        .enabled(idle)
        .show(ui)
        .clicked()
        {
            acts.push(fast_forward_action(BranchRef::local(&b.name), current));
        }
        let merge = crate::i18n::message(
            "repo-core-0006",
            &[
                ("name", b.name.to_string().into()),
                ("current", current.to_string().into()),
            ],
        );
        if self
            .conflict_button(ui, merge, idle, Op::Merge, &b.target)
            .clicked()
        {
            acts.push(merge_action(BranchRef::local(&b.name), current));
        }
        let rebase = crate::i18n::message(
            "repo-core-0013",
            &[
                ("current", current.to_string().into()),
                ("name", b.name.to_string().into()),
            ],
        );
        let rebase = self.conflict_button(ui, rebase, idle, Op::Rebase, &b.target);
        offer(&rebase, || GhostOp::Rebase {
            onto: BranchRef::local(&b.name).full(),
            label: b.name.clone(),
        });
        if rebase.clicked() {
            acts.push(rebase_action(BranchRef::local(&b.name), current));
        }
        if crate::menu_item::MenuItem::new(crate::i18n::message(
            "repo-core-3415",
            &[
                ("current", current.to_string().into()),
                ("name", b.name.to_string().into()),
            ],
        ))
        .icon("git-merge")
        .enabled(idle)
        .show(ui)
        .clicked()
        {
            acts.push(interactive_rebase_action(BranchRef::local(&b.name)));
        }
        ui.separator();
        graph_view::compare_items(ui, acts, BranchRef::local(&b.name), current);
        if Settings::get(ui.ctx()).context_menus.rehearsal {
            crate::menu_item::group_named(
                ui,
                "Advanced",
                crate::i18n::text("dev-integration-ui-advanced"),
                |ui| {
                    crate::repo::interaction::interaction_item(ui, acts, &b.name);
                    crate::repo::rehearse::rehearse_item(ui, acts, BranchRef::local(&b.name));
                },
            );
        }
    }
}
