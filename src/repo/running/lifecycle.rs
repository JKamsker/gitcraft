//! How a feature's own operation takes the tab's busy slot and gives it back (#194). A
//! feature that runs one outside `RepoTab::op` calls these instead of writing the slot, the
//! clock, the retry and the toasts itself.
//!
//! Beginning and ending come in two sizes. An operation proper has a clock, so that a long
//! one can end in a toast: [`RepoTab::begin_op`] and [`RepoTab::end_op`]. A short step that
//! only keeps others out has none: [`RepoTab::hold_busy`] and [`RepoTab::let_go_busy`].
//! Neither starts what waited: call `busy_op_released` once the end is shown.

use std::time::Instant;

use crate::repo::{Action, Notice, RepoTab};

impl RepoTab {
    /// Takes the busy slot for the operation `label`, from now. An operation that failed for
    /// want of a sign-in can still be run again; see [`Self::begin_op_anew`].
    pub(in crate::repo) fn begin_op(&mut self, label: impl Into<String>) {
        self.begin_op_at(label, Instant::now());
    }

    /// [`Self::begin_op`], of an operation that started at `started`.
    pub(in crate::repo) fn begin_op_at(&mut self, label: impl Into<String>, started: Instant) {
        self.busy_op = Some(label.into());
        self.op_started = Some(started);
    }

    /// [`Self::begin_op`], forgetting the operation before: signing in after this one fails
    /// must not run some earlier operation again.
    pub(in crate::repo) fn begin_op_anew(&mut self, label: impl Into<String>) {
        self.begin_op(label);
        self.forget_retry();
    }

    /// Lets go of the busy slot and the clock of the operation that ended; when it started.
    /// Call `log_activity` before it, which reads the clock for how long the operation took.
    pub(in crate::repo) fn end_op(&mut self) -> Option<Instant> {
        self.busy_op = None;
        self.op_started.take()
    }

    /// Takes the busy slot for a step that isn't timed, `label`.
    pub(in crate::repo) fn hold_busy(&mut self, label: impl Into<String>) {
        self.busy_op = Some(label.into());
    }

    /// Lets go of the busy slot alone, of a step [`Self::hold_busy`] took it for, or before
    /// the end that reads the clock. An operation given up ends with [`Self::end_op`]: a clock
    /// left behind would be read as the start of the next step that has none.
    pub(in crate::repo) fn let_go_busy(&mut self) {
        self.busy_op = None;
    }

    /// Nothing is left to run again after signing in.
    pub(in crate::repo) fn forget_retry(&mut self) {
        self.last_op = None;
    }

    /// Shows `notice` as a toast (and a desktop one, while the window isn't looked at).
    pub(in crate::repo) fn toast(&mut self, notice: Notice) {
        self.finished.push(notice);
    }

    /// Runs `action` at the next frame, as if chosen then.
    pub(in crate::repo) fn queue_action(&mut self, action: Action) {
        self.queued.push(action);
    }
}

#[cfg(test)]
#[path = "lifecycle_tests.rs"]
mod tests;
