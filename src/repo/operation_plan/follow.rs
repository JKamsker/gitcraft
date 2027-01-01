//! The push that follows an operation: reviewed in a dialog of its own, so it waits while
//! another one is open. What it follows is done, and asking for that again would not push.

use super::*;

impl RepoTab {
    /// Starts `push`, whose review is a dialog, or keeps it until the one open is closed.
    pub(in crate::repo) fn follow_with_push(&mut self, push: PendingOp, ctx: &egui::Context) {
        if self.dialog_open() {
            self.say(crate::repo::Notice::plain((
                crate::i18n::message(
                    "repo-core-push-waits",
                    &[(
                        "label",
                        crate::repo::messages::display_operation(&push.label).into(),
                    )],
                ),
                false,
            )));
            self.pushes_waiting.push(push);
            return;
        }
        self.run_ops_ex(
            &push.label,
            push.ops,
            push.refresh,
            push.kind,
            push.quiet,
            ctx,
        );
    }

    /// Lets go of the push `label` that waits, if it does.
    pub(in crate::repo) fn forget_waiting_push(&mut self, label: &str) {
        self.pushes_waiting.retain(|push| push.label != label);
    }

    /// Each frame: once no dialog is open and nothing runs, starts the push waiting longest.
    pub(in crate::repo) fn start_waiting_push(&mut self, ctx: &egui::Context) {
        if self.pushes_waiting.is_empty()
            || self.busy_op.is_some()
            || self.dialog_open()
            || self.snapshot_pending()
        {
            return;
        }
        let push = self.pushes_waiting.remove(0);
        self.follow_with_push(push, ctx);
    }
}
