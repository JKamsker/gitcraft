//! Windows left (closed, or opened on another branch) while what they hold was being saved:
//! kept until the save is known to be done, so that one that is refused or fails doesn't take
//! what was typed with it.

use super::Window;
use crate::repo::{Notice, RepoTab};

impl RepoTab {
    /// Takes the window away; kept aside while its save is under way.
    pub(super) fn leave_task_context(&mut self) {
        let window = self.task_context.window.take();
        (self.task_context.left).extend(window.filter(|w| w.saving && w.pending.is_some()));
    }

    /// The window left on `branch` whose save isn't done, to go on with.
    pub(super) fn left_task_context(&mut self, branch: &str) -> Option<Window> {
        let left = &mut self.task_context.left;
        let at = left.iter().position(|w| w.branch == branch)?;
        Some(left.remove(at))
    }

    /// The window waiting for the answer to `request`, whether it is shown or was left.
    pub(super) fn asking_task_context(&mut self, request: u64) -> Option<&mut Window> {
        let state = &mut self.task_context;
        (state.window.iter_mut().chain(&mut state.left)).find(|w| w.pending == Some(request))
    }

    /// After a write: forgets the left windows whose save was done. One whose save wasn't is
    /// shown again; while another is open, the tab says so and it waits to be opened.
    pub(super) fn settle_left_task_contexts(&mut self) {
        let state = &mut self.task_context;
        let failed = |w: &Window| w.said.as_ref().is_some_and(|(_, failed)| *failed);
        state.left.retain(|w| w.pending.is_some() || failed(w));
        let Some(at) = state.left.iter().position(|w| w.pending.is_none()) else {
            return;
        };
        if state.window.is_none() {
            state.window = Some(state.left.remove(at));
            return;
        }
        let args = [("branch", state.left[at].branch.clone().into())];
        let text = crate::i18n::message("task-context-left-unsaved", &args);
        self.status = Some(Notice::plain((text, true)));
    }
}
