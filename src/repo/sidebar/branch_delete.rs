//! Deleting a local branch, alone or with the branch it tracks on the remote.

use egui::Ui;

use crate::git::Branch;
use crate::menu_item::MenuItem;
use crate::repo::ghost::{GhostOp, offer};
use crate::repo::{Action, Dialog, RepoTab, Undo};

mod plans;
pub(in crate::repo) use plans::{delete_many, redo_delete};

impl RepoTab {
    /// Delete…, and Delete locally and on the remote… when `b` tracks a branch that is there.
    pub(super) fn delete_items(&self, ui: &mut Ui, acts: &mut Vec<Action>, b: &Branch, idle: bool) {
        // git refuses to delete a branch checked out in another worktree: with the remote's
        // deleted first (-D), that would leave its commits on no ref and nothing to undo.
        let elsewhere = self
            .worktrees
            .iter()
            .any(|w| !w.current && w.branch.as_deref() == Some(b.name.as_str()));
        let why = if elsewhere {
            crate::i18n::text("repo-core-3359")
        } else {
            crate::i18n::text("repo-core-3360")
        };
        let refused = (b.is_head || elsewhere).then_some(why);
        let local_ref = format!("refs/heads/{}", b.name);
        // Where the upstream is, on the remote and here.
        let upstream = (!b.upstream_gone())
            .then(|| self.split_upstream(&b.upstream))
            .flatten()
            .zip(
                self.refs
                    .remotes
                    .iter()
                    .flat_map(|(_, bs)| bs)
                    .find(|r| r.name == b.upstream),
            );
        let delete = MenuItem::new(crate::i18n::text("repo-core-1117"))
            .icon("minus")
            .enabled(idle)
            .refused(refused)
            // The entry below, for the remote too, says the same reason.
            .explained_below(upstream.is_some())
            .show(ui);
        offer(&delete, || GhostOp::DeleteBranch {
            branch: b.name.clone(),
            remote: false,
        });
        if delete.clicked() {
            let plans::Deletion {
                plain,
                forced,
                undo,
                redo,
            } = plans::delete_here(b);
            acts.push(Action::Dialog(
                Dialog::confirm(
                    "Delete branch",
                    crate::i18n::message("repo-core-3362", &[("name", b.name.to_string().into())]),
                    crate::i18n::text("repo-core-1115"),
                    plain,
                    Some((crate::i18n::text("repo-core-3363").to_owned(), forced)),
                )
                .undo(Undo::Custom { undo, redo })
                .preview_of(self.delete_preview(&[&b.target], vec![local_ref.clone()])),
            ));
        }
        let Some(((remote, name), tracked)) = upstream else {
            return;
        };
        let both = MenuItem::new(crate::i18n::message(
            "repo-core-3364",
            &[("remote", remote.to_string().into())],
        ))
        .icon("minus")
        .enabled(idle)
        .refused(refused)
        .show(ui)
        .on_hover_text(crate::i18n::message(
            "repo-core-3365",
            &[
                ("upstream", b.upstream.to_string().into()),
                ("remote", remote.to_string().into()),
            ],
        ));
        offer(&both, || GhostOp::DeleteBranch {
            branch: b.name.clone(),
            remote: true,
        });
        if both.clicked() {
            let plans::Deletion {
                plain,
                forced,
                undo,
                redo,
            } = plans::delete_with_remote(
                b,
                &remote,
                name,
                &tracked.target,
                self.track_ops(&b.name, &b.upstream),
            );
            acts.push(Action::Dialog(
                Dialog::confirm(
                    "Delete branch locally and on the remote",
                    crate::i18n::message(
                        "repo-core-3368",
                        &[
                            ("name", b.name.to_string().into()),
                            ("name2", name.to_string().into()),
                            ("remote", remote.to_string().into()),
                        ],
                    ),
                    crate::i18n::text("repo-core-3369"),
                    plain,
                    Some((crate::i18n::text("repo-core-3363").to_owned(), forced)),
                )
                .undo(Undo::Custom { undo, redo })
                // Commits pushed there that this branch hasn't go with the remote branch too.
                .preview_of(self.delete_preview(
                    &[&b.target, &tracked.target],
                    vec![local_ref, format!("refs/remotes/{}", tracked.name)],
                )),
            ));
        }
    }
}
