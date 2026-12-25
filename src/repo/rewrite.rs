//! Rewriting history: editing a commit's message, and the interactive rebase.

mod act;
pub(super) mod palette;
pub(crate) use act::RewriteAct;
pub(in crate::repo) mod plans;
#[path = "core_seams/rebase_execution.rs"]
mod rebase_execution;

use super::{Msg, Refresh, RepoTab, Undo, rebase, short, spawn_or};
use crate::git;
use crate::repo::navigate::CentralPage;

impl RepoTab {
    /// The latest commit is amended (its message only, whatever is staged); an older one is
    /// reworded by an interactive rebase from its parent.
    pub(super) fn reword_commit(&mut self, hash: String, message: String, ctx: &egui::Context) {
        if self.busy_op.is_some() {
            return;
        }
        self.close_message_editor();
        if hash == self.refs.head {
            let guarded = plans::amend_message_steps(
                &self.checked_out_ref(),
                &hash,
                &message,
                self.gerrit.is_some(),
            );
            self.run_undoable(
                &format!("Edit the message of {}", short(&hash)),
                guarded,
                Refresh::All,
                Undo::HeadMove { mode: "--keep" },
                ctx,
            );
            return;
        }
        let path = self.path.clone();
        let (lost_hash, lost_message) = (hash.clone(), message.clone());
        let failed = |e| Msg::RewordCommits {
            hash: lost_hash,
            message: lost_message,
            result: Err(e),
        };
        spawn_or(&self.tx, ctx, failed, move || {
            let result = git::rebase_commits(&path, &format!("{hash}^"));
            Msg::RewordCommits {
                hash,
                message,
                result,
            }
        });
    }

    /// Rewords the older commit `hash` with a rebase of `result`, the commits after its parent.
    pub(super) fn reword_older(
        &mut self,
        hash: String,
        message: String,
        result: Result<Vec<git::RebaseCommit>, String>,
        ctx: &egui::Context,
    ) {
        let result = result.and_then(|commits| {
            let onto = format!("{hash}^");
            let mut editor = rebase::RebaseEditor::new(onto, short(&hash).to_owned(), commits);
            let entry = editor
                .entries
                .iter_mut()
                .find(|e| e.commit.hash == hash)
                .ok_or(crate::i18n::text("repo-core-3188"))?;
            entry.step = rebase::Step::Reword;
            entry.message = message;
            if let Some(problem) = editor.problem() {
                return Err(problem);
            }
            Ok(editor)
        });
        match result {
            Ok(editor) => self.with_rebase_command(editor, ctx, move |tab, command, ctx| {
                tab.reword_ready(&hash, command, ctx);
            }),
            Err(e) => {
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-3322", &[("e", e.to_string().into())]),
                    true,
                )))
            }
        }
    }

    /// Writes `editor`'s todo list and messages where git runs (on another machine, in the
    /// background), then `then` with the rebase command and the head it starts from.
    pub(super) fn with_rebase_command(
        &mut self,
        editor: rebase::RebaseEditor,
        ctx: &egui::Context,
        then: impl FnOnce(&mut RepoTab, Result<(Vec<String>, String), String>, &egui::Context)
        + Send
        + 'static,
    ) {
        let repo = self.path.clone();
        self.here_or_later(ctx, move || Ok((editor.command(&repo)?, editor.head)), then);
    }

    /// Runs the reword of `hash` once its rebase command is ready.
    fn reword_ready(
        &mut self,
        hash: &str,
        result: Result<(Vec<String>, String), String>,
        ctx: &egui::Context,
    ) {
        match result {
            // Started while something else ran: say so rather than drop it.
            Ok(_) if self.busy_op.is_some() => {
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message(
                        "repo-core-3323",
                        &[(
                            "self",
                            self.busy_op
                                .as_deref()
                                .unwrap_or_default()
                                .to_string()
                                .into(),
                        )],
                    ),
                    true,
                )));
            }
            // The todo list replaces the commits read: not one made since.
            Ok((command, head)) => self.run_undoable(
                &format!("Edit the message of {}", short(hash)),
                plans::guarded_rewrite(&self.checked_out_ref(), &head, command),
                Refresh::All,
                Undo::HeadMove { mode: "--keep" },
                ctx,
            ),
            Err(e) => {
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-3322", &[("e", e.to_string().into())]),
                    true,
                )))
            }
        }
    }

    /// The full ref of the branch checked out as this tab last read it, empty when HEAD is
    /// detached. An operation on HEAD expects it (`expect_symref`): another branch at the same
    /// commit passes a check of HEAD's commit, and a rewrite would then rewrite that branch.
    pub(super) fn checked_out_ref(&self) -> String {
        self.refs
            .current
            .as_deref()
            .map(|b| format!("refs/heads/{b}"))
            .unwrap_or_default()
    }

    /// Reads the commits after `onto`, for the interactive rebase editor.
    /// Only the last read asked for opens the editor (see `Msg::RebaseCommits`).
    pub(super) fn interactive_rebase(&mut self, onto: String, label: String, ctx: &egui::Context) {
        self.rebase_commits_request = self.rebase_commits_request.wrapping_add(1);
        let request = self.rebase_commits_request;
        let path = self.path.clone();
        let (lost_onto, lost_label) = (onto.clone(), label.clone());
        let failed = move |e| Msg::RebaseCommits {
            request,
            onto: lost_onto,
            label: lost_label,
            result: Err(e),
        };
        spawn_or(&self.tx, ctx, failed, move || {
            // Pinned to the commit it is now: should `onto` (a branch) move while the editor is
            // open, the commits between would be replayed without being in the todo list, and
            // so dropped.
            let onto = match git::resolve(&path, &onto) {
                Ok(commit) => commit,
                Err(e) => {
                    return Msg::RebaseCommits {
                        request,
                        onto,
                        label,
                        result: Err(e),
                    };
                }
            };
            let result = git::rebase_commits(&path, &onto);
            Msg::RebaseCommits {
                request,
                onto,
                label,
                result,
            }
        });
    }

    /// Opens the interactive rebase editor on the commits `interactive_rebase` read. The
    /// answer to a read asked for before the last one neither opens nor reports anything.
    pub(super) fn open_rebase(
        &mut self,
        request: u64,
        onto: String,
        label: String,
        result: Result<Vec<git::RebaseCommit>, String>,
    ) {
        if request != self.rebase_commits_request {
            return;
        }
        match result {
            Ok(commits) if commits.is_empty() => {
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message(
                        "repo-core-3324",
                        &[(
                            "label",
                            crate::repo::messages::display_operation(&label).into(),
                        )],
                    ),
                    true,
                )));
            }
            Ok(commits) => {
                self.take_central_area(CentralPage::Rebase);
                let mut editor = rebase::RebaseEditor::new(onto, label, commits);
                editor.branch_guard = Some(self.checked_out_ref());
                self.rebase = Some(editor);
            }
            Err(e) => {
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-3325", &[("e", e.to_string().into())]),
                    true,
                )))
            }
        }
    }

    /// Explicit impact and pushed-history confirmation shared by menu and palette rebases.
    pub(super) fn ask_plain_rebase(&mut self, onto: String, label: String, ctx: &egui::Context) {
        if self.busy_op.is_some() {
            return;
        }
        self.plain_rebase_request = self.plain_rebase_request.wrapping_add(1);
        let requested = self.plain_rebase_request;
        let branch = self.refs.current.clone().unwrap_or_else(|| "HEAD".into());
        let head = self.refs.head.clone();
        let guard = self.checked_out_ref();
        let upstream = self.upstream_ref(&branch);
        let repo = self.path.clone();
        self.then(
            ctx,
            move || -> Result<String, String> {
                let pinned = git::forecast_run(
                    &repo,
                    &[
                        "--no-lazy-fetch",
                        "rev-parse",
                        "--verify",
                        "--end-of-options",
                        &format!("{onto}^{{commit}}"),
                    ],
                    &[],
                    &[0],
                    &|| true,
                )?;
                let pinned = pinned.trim().to_owned();
                if !git::investigations::oid(&pinned) {
                    return Err(crate::i18n::text("repo-core-3328").into());
                }
                Ok(pinned)
            },
            move |tab, result, ctx| {
                if tab.plain_rebase_request != requested || tab.dialog.is_some() {
                    return;
                }
                let pinned = match result {
                    Ok(p) => p,
                    Err(e) => {
                        tab.status = Some(crate::repo::Notice::plain((
                            crate::i18n::message("repo-core-3329", &[("e", e.to_string().into())]),
                            true,
                        )));
                        return;
                    }
                };
                if tab.busy_op.is_some() || tab.refs.head != head || tab.checked_out_ref() != guard
                {
                    tab.status = Some(crate::repo::Notice::plain((
                        crate::i18n::text("repo-core-3330").into(),
                        true,
                    )));
                    return;
                }
                let ask = git::PreviewAsk::rebase(&branch, &head, &pinned, upstream);
                let steps = plans::plain_rebase_steps(&guard, &head, &pinned);
                tab.open_dialog(
                    super::Dialog::confirm(
                        &label,
                        crate::i18n::text("repo-core-3331").into(),
                        crate::i18n::text("repo-core-3051"),
                        steps,
                        None,
                    )
                    .undo(Undo::HeadMove { mode: "--keep" })
                    .preview(
                        ask,
                        crate::i18n::message(
                            "repo-core-3332",
                            &[("branch", branch.to_string().into())],
                        ),
                    ),
                    ctx,
                );
            },
        );
    }

    pub(super) fn ask_run_rebase(&mut self, ctx: &egui::Context) {
        let guard = self.checked_out_ref();
        let Some(editor) = self.rebase.as_mut() else {
            return;
        };
        if editor.problem().is_some() || editor.starting || self.busy_op.is_some() {
            return;
        }
        if let Some(reason) = editor.moved(&self.refs.head) {
            self.status = Some(crate::repo::Notice::plain((reason, true)));
            return;
        }
        if let Err(reason) = editor.approve(&guard) {
            self.status = Some(crate::repo::Notice::plain((reason, true)));
            return;
        }
        let id = editor.id;
        let Some(editor) = self.rebase.as_ref() else {
            return;
        };
        let branch = self.refs.current.as_deref().unwrap_or("HEAD");
        let ask = git::PreviewAsk::rebase(
            branch,
            &editor.head,
            &editor.onto,
            self.upstream_ref(branch),
        );
        let mut described = vec![format!(
            "git rebase -i --autostash {}{}{}",
            if editor.update_refs {
                "--update-refs "
            } else {
                ""
            },
            if editor.no_ff { "--no-ff " } else { "" },
            if editor.onto.is_empty() {
                "--root"
            } else {
                &editor.onto
            }
        )];
        described.extend(
            editor
                .entries
                .iter()
                .map(|e| format!("todo: {} {} {}", e.step.label(), e.commit.hash, e.message)),
        );
        self.open_dialog(
            super::Dialog::confirm(
                "Interactive rebase",
                crate::i18n::text("repo-core-3338").into(),
                crate::i18n::text("repo-core-3242"),
                Vec::new(),
                None,
            )
            .instead(
                super::Action::Rewrite(RewriteAct::ConfirmedRebase(id)),
                described,
            )
            .undo(Undo::HeadMove { mode: "--keep" })
            .preview(
                ask,
                crate::i18n::message("repo-core-3339", &[("branch", branch.to_string().into())]),
            ),
            ctx,
        );
    }

    pub(super) fn confirmed_rebase(&mut self, id: u64, ctx: &egui::Context) {
        let guard = self.checked_out_ref();
        if !self
            .rebase
            .as_ref()
            .is_some_and(|editor| editor.id == id && editor.approved(&guard, &self.refs.head))
        {
            self.status = Some(crate::repo::Notice::plain((
                crate::i18n::text("repo-core-3340").into(),
                true,
            )));
            return;
        }
        self.run_rebase(ctx);
    }
}

/// A rebase ready to run: its command, the HEAD it starts from, and the branches it moves along
/// (their commit before, the ref).
type Ready = (Vec<String>, String, Vec<(String, String)>);

#[cfg(test)]
#[path = "direct_tests/rewrite_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "direct_tests/rebase_read_tests.rs"]
mod read_tests;
