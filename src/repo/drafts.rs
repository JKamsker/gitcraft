//! What the tab has typed and not used, as kept by [`crate::drafts`]: taken out of the tab to be
//! saved, and put back when the repository is opened again.

use std::path::PathBuf;

use crate::drafts::{RebaseDraft, RebaseStep, RepoDrafts};
use crate::git::RebaseCommit;

use super::RepoTab;
use super::rebase::{Entry, RebaseEditor, Step};

/// Which drafts a tab has, cheap to tell each frame: one going away (a commit made, a comment
/// sent, a rebase started or cancelled) is saved at once, not a few seconds later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DraftShape {
    commit: bool,
    rebase: bool,
    /// The boxes with text in them, over all pull requests: one sent while another still has
    /// text counts too.
    pull_requests: usize,
}

impl DraftShape {
    /// That of a pull request in a tab of its own, with text in `boxes` of its boxes.
    pub(crate) fn of_review(boxes: usize) -> Self {
        Self {
            pull_requests: boxes,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(commit: bool, rebase: bool, pull_requests: usize) -> Self {
        Self {
            commit,
            rebase,
            pull_requests,
        }
    }

    /// Whether something there in `before` is gone now.
    pub(crate) fn lost_since(self, before: Self) -> bool {
        (before.commit && !self.commit)
            || (before.rebase && !self.rebase)
            || self.pull_requests < before.pull_requests
    }
}

impl RepoTab {
    /// The drafts of this view and of its parked worktrees, by repository.
    pub(crate) fn all_drafts(&self) -> Vec<(PathBuf, RepoDrafts)> {
        std::iter::once(self)
            .chain(self.parked.iter().map(|p| &**p))
            .filter(|tab| tab.commit_editor.drafts_restored())
            .map(|tab| (tab.path.clone(), tab.drafts()))
            .collect()
    }

    /// The shapes of this view's drafts and of its parked worktrees', by repository.
    pub(crate) fn draft_shapes(&self) -> Vec<(PathBuf, DraftShape)> {
        std::iter::once(self)
            .chain(self.parked.iter().map(|p| &**p))
            .filter(|tab| tab.commit_editor.drafts_restored())
            .map(|tab| (tab.path.clone(), tab.draft_shape()))
            .collect()
    }

    fn draft_shape(&self) -> DraftShape {
        DraftShape {
            commit: self.commit_editor.has_text(),
            rebase: self.rebase.is_some(),
            pull_requests: self.pr_drafts.boxes_with_text(),
        }
    }

    /// What this view has typed and not used.
    pub(crate) fn drafts(&self) -> RepoDrafts {
        // The page open knows its latest commit, which a line picked on it goes with.
        let shown = self.pr_view.as_ref();
        let head = shown.and_then(|view| Some((view.number, view.head()?)));
        RepoDrafts {
            commit: self.commit_editor.draft(),
            pull_requests: self.pr_drafts.texts(head),
            rebase: self.rebase.as_ref().map(rebase_draft),
        }
    }

    /// Puts back the drafts kept for this repository; says why when they couldn't be read.
    pub(super) fn restore_drafts(&mut self) {
        match crate::drafts::load(&self.path) {
            Ok(drafts) => self.put_back(drafts),
            Err(e) => {
                self.say(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-4076", &[("e", e.to_string().into())]),
                    true,
                )));
            }
        }
    }

    /// Puts `drafts` back into this view.
    pub(super) fn put_back(&mut self, drafts: RepoDrafts) {
        self.restore_commit_message(drafts.commit);
        self.restore_pr_texts(drafts.pull_requests);
        match drafts.rebase.map(rebase_editor) {
            Some(Some(editor)) => {
                self.rebase = Some(editor);
                self.say(crate::repo::Notice::plain((
                    crate::i18n::text("repo-core-4077").to_owned(),
                    false,
                )));
            }
            Some(None) => {
                self.say(crate::repo::Notice::plain((
                    crate::i18n::text("repo-core-4078").to_owned(),
                    true,
                )));
            }
            None => {}
        }
    }
}

fn rebase_draft(editor: &RebaseEditor) -> RebaseDraft {
    RebaseDraft {
        onto: editor.onto.clone(),
        onto_label: editor.onto_label.clone(),
        head: editor.head.clone(),
        entries: editor
            .entries
            .iter()
            .map(|entry| RebaseStep {
                hash: entry.commit.hash.clone(),
                author: entry.commit.author.clone(),
                email: entry.commit.email.clone(),
                summary: entry.commit.summary.clone(),
                original: entry.commit.message.clone(),
                merge: entry.commit.merge,
                step: step_name(entry.step).to_owned(),
                message: entry.message.clone(),
            })
            .collect(),
    }
}

/// The editor `draft` was saved from. Its HEAD is the one the commits were read at, so
/// starting it once the branch has moved is refused, as it was before. `None` when a step is
/// one this version doesn't know: guessing it would rebase other than what was set up.
fn rebase_editor(draft: RebaseDraft) -> Option<RebaseEditor> {
    let mut editor = RebaseEditor::new(draft.onto, draft.onto_label, Vec::new());
    editor.head = draft.head;
    editor.entries = draft
        .entries
        .into_iter()
        .map(|saved| {
            Some(Entry {
                step: step_named(&saved.step)?,
                message: saved.message,
                commit: RebaseCommit {
                    hash: saved.hash,
                    author: saved.author,
                    email: saved.email,
                    summary: saved.summary,
                    message: saved.original,
                    merge: saved.merge,
                },
            })
        })
        .collect::<Option<_>>()?;
    Some(editor)
}

fn step_name(step: Step) -> &'static str {
    match step {
        Step::Pick => "pick",
        Step::Reword => "reword",
        Step::Squash => "squash",
        Step::Fixup => "fixup",
        Step::Drop => "drop",
        Step::Edit => "edit",
    }
}

/// The step saved as `name`, if this version knows it.
fn step_named(name: &str) -> Option<Step> {
    Some(match name {
        "pick" => Step::Pick,
        "reword" => Step::Reword,
        "squash" => Step::Squash,
        "fixup" => Step::Fixup,
        "drop" => Step::Drop,
        "edit" => Step::Edit,
        _ => return None,
    })
}
