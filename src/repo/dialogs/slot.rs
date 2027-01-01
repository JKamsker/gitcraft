//! The dialog a tab shows: one at a time (#194). Any feature may ask for one, and a dialog's
//! fields are its feature's to change. What is open can be read as the `Option<Dialog>` it is;
//! opening and closing go through the methods below. A feature whose answer comes late is to
//! close or replace only the dialog it asked for, not one opened since: it asks
//! [`RepoTab::may_open_late`] first, as nothing here checks that for it.

use super::Dialog;
use crate::repo::{Notice, RepoTab};

/// The dialog open, if any. Only the methods of [`RepoTab`] below put one in it.
#[derive(Default)]
pub(in crate::repo) struct DialogSlot(Option<Dialog>);

impl std::ops::Deref for DialogSlot {
    type Target = Option<Dialog>;

    fn deref(&self) -> &Option<Dialog> {
        &self.0
    }
}

impl DialogSlot {
    /// For the window that draws it, which borrows the rest of the tab too.
    pub(super) fn open_mut(&mut self) -> Option<&mut Dialog> {
        self.0.as_mut()
    }
}

impl RepoTab {
    /// Shows `dialog` as it is, instead of the one that is open. A confirmation whose effect is
    /// to be read, or a new worktree whose folder is to be suggested, opens with
    /// [`Self::open_dialog`].
    pub(in crate::repo) fn show_dialog(&mut self, dialog: Dialog) {
        self.dialog.0 = Some(dialog);
    }

    /// Whether an answer that came in the background may open its dialog, which asks about
    /// `label`. Not over one opened since: what was typed there would be lost, and an Enter
    /// meant for it would confirm something else. The answer then counts as a dialog dismissed
    /// at once, and the status line says that nothing was started.
    pub(in crate::repo) fn may_open_late(&mut self, label: &str) -> bool {
        let free = !self.dialog_open();
        if !free {
            self.say(Notice::plain((
                crate::i18n::message(
                    "repo-core-late-dialog",
                    &[(
                        "label",
                        crate::repo::messages::display_operation(label).into(),
                    )],
                ),
                true,
            )));
        }
        free
    }

    /// Whether a dialog of this tab is open, those with a window of their own included. Not the
    /// windows that leave the rest of the tab usable: work goes on beside them.
    pub(in crate::repo) fn dialog_open(&self) -> bool {
        self.release.is_some()
            || self.lfs_storage.panel_open()
            || self.dialog_open_besides_network_windows()
    }

    /// [`Self::dialog_open`], but for the windows that stay open while what they started runs
    /// over the network, and may need a sign-in: a release and the LFS storage.
    pub(in crate::repo) fn dialog_open_besides_network_windows(&self) -> bool {
        self.dialog.is_some()
            || self.agents.dialog.is_some()
            || self.package.is_some()
            || self.hotfix.finish.is_some()
            || self.bakeoff.picker.is_some()
            || self.stacks.modal_open()
            || self.issue_picker_open()
            || self.fence.editor.is_some()
            || (self.lfs && self.lfs_locks.panel_open())
            || self.drift.as_ref().is_some_and(|view| !view.hidden)
            || self.collisions.as_ref().is_some_and(|view| view.shown())
            || self.owners.lint.is_some()
            || self.unity.panel_open()
            || self.keep_both.as_ref().is_some_and(|k| k.modal())
    }

    /// Closes the dialog, whichever is open.
    pub(crate) fn close_dialog(&mut self) {
        self.dialog.0 = None;
    }

    /// Closes the dialog if it is the one `which` knows, and says whether it did.
    pub(in crate::repo) fn close_dialog_if(&mut self, which: impl FnOnce(&Dialog) -> bool) -> bool {
        let closes = self.dialog.as_ref().is_some_and(which);
        if closes {
            self.close_dialog();
        }
        closes
    }

    /// The dialog open, for the feature it belongs to to change what it holds.
    pub(in crate::repo) fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        self.dialog.open_mut()
    }

    /// The dialog open, which is then closed.
    #[cfg(test)]
    pub(in crate::repo) fn take_dialog(&mut self) -> Option<Dialog> {
        self.dialog.0.take()
    }
}

#[cfg(test)]
#[path = "slot_tests.rs"]
mod tests;
