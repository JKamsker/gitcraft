//! What waits (Fetch, Pull, Push) while a dialog asks to confirm an operation past the fence:
//! it was asked for on top of that operation, so it neither runs ahead of the answer nor stays
//! queued once the dialog is closed without one (#195).

use super::PAST;
use crate::repo::notice::operation::{Failure, Status};
use crate::repo::{Dialog, Notice, RepoTab};

/// The operation the dialog asks about.
pub(super) struct Asked {
    label: String,
    confirmed: bool,
}

impl Asked {
    pub(super) fn new(label: &str) -> Self {
        Self {
            label: label.to_owned(),
            confirmed: false,
        }
    }
}

impl RepoTab {
    /// Whether the dialog that asks to go past the fence is open: what waits is its
    /// operation's, whatever else ends meanwhile (a background fetch).
    pub(in crate::repo) fn fence_asking(&self) -> bool {
        self.fence.asked.is_some()
            && matches!(&self.dialog, Some(Dialog::Confirm { title, .. }) if title.ends_with(PAST))
    }

    /// The operation confirmed (labelled `label`) goes through the gate.
    pub(super) fn fence_confirmed(&mut self, label: &str) {
        if let Some(asked) = &mut self.fence.asked
            && label.strip_suffix(PAST) == Some(asked.label.as_str())
        {
            asked.confirmed = true;
        }
    }

    /// Each poll, before anything else ends: once that dialog is gone, what waited is left to
    /// the operation confirmed if it started, and dropped otherwise, as after one cancelled.
    pub(in crate::repo) fn fence_dialog_answered(&mut self, ctx: &egui::Context) {
        if self.fence_asking() {
            return;
        }
        let Some(asked) = self.fence.asked.take() else {
            return;
        };
        // Another one may hold the slot (a background fetch): then the one confirmed was refused.
        let runs = self.busy_op.as_deref().and_then(|op| op.strip_suffix(PAST));
        if self.waiting.is_empty() || (asked.confirmed && runs == Some(asked.label.as_str())) {
            return;
        }
        // One confirmed that didn't start has said why.
        if !asked.confirmed {
            self.status = Some(Notice::operation(Status::Cancelled {
                label: asked.label,
                error: Failure::capture(crate::git::CANCELLED, None),
                left_locks: false,
            }));
        }
        self.after_op(false, false, ctx);
    }
}

#[cfg(test)]
#[path = "waiters_tests.rs"]
mod tests;
