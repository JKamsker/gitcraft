//! The push that follows an operation: reviewed in a dialog of its own, so it waits while
//! another one is open or something else runs. What it follows is done, and asking for that
//! again would not push.

use super::*;

impl RepoTab {
    /// Starts `push`, whose review is a dialog, or keeps it until it can.
    pub(in crate::repo) fn follow_with_push(&mut self, push: PendingOp, ctx: &egui::Context) {
        if !self.following_push_can_start() {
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

    /// Whether nothing is open or under way that the review of a push would come in between: a
    /// push in the reviewer echo or after a sign-off, or a sign-in being checked, isn't the
    /// running operation yet, but is about to be.
    fn following_push_can_start(&self) -> bool {
        self.busy_op.is_none()
            && !self.dialog_open()
            && !self.snapshot_pending()
            && !self.https_checking
            && !self.echo_holds_push()
            && !self.sign_off_push_due()
    }

    /// Each frame: once it can, starts the push waiting longest.
    pub(in crate::repo) fn start_waiting_push(&mut self, ctx: &egui::Context) {
        if self.pushes_waiting.is_empty() {
            return;
        }
        if !self.following_push_can_start() {
            // What ends the wait may draw no frame after its own.
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        let push = self.pushes_waiting.remove(0);
        self.follow_with_push(push, ctx);
    }
}
