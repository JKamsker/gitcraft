//! What is typed in the commit box and not committed yet: the message, whether it amends the
//! last commit, and a request to put the cursor in the summary (#194). The commit box edits
//! the text in place; every other feature reads it, or goes through one of the transitions
//! below (a message put in, the message used, the drafts restored).

use crate::drafts::CommitDraft;
use crate::repo::RepoTab;

#[derive(Default)]
pub(in crate::repo) struct CommitEditor {
    summary: String,
    body: String,
    amending: bool,
    /// Put the cursor in the summary on the next frame (the commit key, with no summary
    /// written yet).
    focus: bool,
    /// Saved drafts have been restored; an unopened lazy tab must not overwrite them.
    restored: bool,
}

impl CommitEditor {
    pub(in crate::repo) fn summary(&self) -> &str {
        &self.summary
    }

    pub(in crate::repo) fn description(&self) -> &str {
        &self.body
    }

    /// The next commit amends the last one.
    pub(in crate::repo) fn amending(&self) -> bool {
        self.amending
    }

    /// Something is typed, more than spaces.
    pub(in crate::repo) fn has_text(&self) -> bool {
        self.has_summary() || !self.body.trim().is_empty()
    }

    pub(in crate::repo) fn has_summary(&self) -> bool {
        !self.summary.trim().is_empty()
    }

    pub(in crate::repo) fn drafts_restored(&self) -> bool {
        self.restored
    }

    /// What is kept of it across restarts.
    pub(in crate::repo) fn draft(&self) -> CommitDraft {
        let draft = CommitDraft {
            summary: self.summary.clone(),
            body: self.body.clone(),
            amend: self.amending,
        };
        if draft.is_empty() {
            CommitDraft::default()
        } else {
            draft
        }
    }

    pub(super) fn summary_mut(&mut self) -> &mut String {
        &mut self.summary
    }

    pub(super) fn description_mut(&mut self) -> &mut String {
        &mut self.body
    }

    pub(super) fn put_message(&mut self, summary: String, body: String) {
        self.summary = summary;
        self.body = body;
    }

    pub(super) fn set_amending(&mut self, amending: bool) {
        self.amending = amending;
    }

    /// Whether the summary was to take the cursor, which it then has.
    pub(super) fn take_focus_request(&mut self) -> bool {
        std::mem::take(&mut self.focus)
    }
}

impl RepoTab {
    /// Puts a message written for the user (by the AI tool) in the box, as if typed.
    pub(in crate::repo) fn write_commit_message(&mut self, summary: String, body: String) {
        self.commit_editor.put_message(summary, body);
    }

    /// The message was used (committed, or a rebase went on with it): the box starts over.
    pub(in crate::repo) fn clear_commit_message(&mut self) {
        self.commit_editor.put_message(String::new(), String::new());
        self.commit_editor.amending = false;
    }

    /// The summary takes the cursor on the next frame.
    pub(in crate::repo) fn focus_commit_summary(&mut self) {
        self.commit_editor.focus = true;
    }

    /// The drafts kept for this repository are in: `draft` is this box's.
    pub(in crate::repo) fn restore_commit_message(&mut self, draft: CommitDraft) {
        self.commit_editor.restored = true;
        // "Amend" isn't ticked again: the last commit may be another one by now (one made in
        // a terminal), which a click would then rewrite.
        if !draft.is_empty() {
            self.commit_editor.put_message(draft.summary, draft.body);
        }
    }
}

/// What tests type, tick and look at, as the box would.
#[cfg(test)]
impl CommitEditor {
    pub(in crate::repo) fn type_summary(&mut self, summary: &str) {
        self.summary = summary.to_owned();
    }

    pub(in crate::repo) fn type_description(&mut self, body: &str) {
        self.body = body.to_owned();
    }

    pub(in crate::repo) fn tick_amend(&mut self) {
        self.amending = true;
    }

    pub(in crate::repo) fn wants_focus(&self) -> bool {
        self.focus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_used_message_leaves_nothing_behind_and_keeps_the_drafts_restored() {
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred("/nonexistent/commit-editor".into(), &ctx);
        assert!(!tab.commit_editor.drafts_restored());
        tab.restore_commit_message(CommitDraft {
            summary: "kept".into(),
            body: "text".into(),
            amend: true,
        });
        let editor = &tab.commit_editor;
        assert_eq!((editor.summary(), editor.description()), ("kept", "text"));
        assert!(!editor.amending(), "amend is not ticked again");
        tab.commit_editor.tick_amend();
        tab.clear_commit_message();
        let editor = &tab.commit_editor;
        assert!(!editor.has_text() && !editor.amending() && editor.drafts_restored());
        assert_eq!(editor.draft(), CommitDraft::default());
    }

    #[test]
    fn an_empty_draft_keeps_what_was_typed_before_it_was_read() {
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred("/nonexistent/commit-editor".into(), &ctx);
        tab.write_commit_message("typed first".into(), String::new());
        tab.restore_commit_message(CommitDraft::default());
        assert_eq!(tab.commit_editor.summary(), "typed first");
    }

    #[test]
    fn a_focus_request_is_taken_once() {
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred("/nonexistent/commit-editor".into(), &ctx);
        tab.focus_commit_summary();
        assert!(tab.commit_editor.take_focus_request());
        assert!(!tab.commit_editor.take_focus_request());
    }
}
