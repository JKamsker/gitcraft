use super::*;

/// Ownership retained while a partial patch is being written, possibly over SSH/WSL.
/// A read epoch changes at reload start, before new data (or a read error) can arrive.
pub(in crate::repo) struct PreparedPick {
    path: PathBuf,
    read: u64,
    epoch: u64,
    key: DiffKey,
    request: u64,
    pick: diff::Pick,
    label: String,
    preparing: String,
    started: Instant,
}

impl RepoTab {
    /// Stages, unstages or discards the chosen lines of the open working-tree diff.
    pub(in crate::repo) fn pick_lines(
        &mut self,
        pick: diff::Pick,
        lines: &std::collections::BTreeSet<usize>,
        ctx: &egui::Context,
    ) {
        let Some((patch, prepared)) = self.prepare_picked(pick, lines) else {
            return;
        };
        let repo = prepared.path.clone();
        let save = move || git::save_patch_for(&repo, &patch);
        let then = move |tab: &mut RepoTab, saved, ctx: &egui::Context| {
            tab.picked_prepared(prepared, saved, ctx);
        };
        if crate::remote::is_remote(&self.path) {
            // A save lost before it ran fails, which lets the slot go.
            self.then_or(ctx, false, Err, save, then);
        } else {
            let saved = save();
            then(self, saved, ctx);
        }
    }

    /// Capture the displayed patch and its ownership before starting any asynchronous write.
    pub(in crate::repo) fn prepare_picked(
        &mut self,
        pick: diff::Pick,
        lines: &std::collections::BTreeSet<usize>,
    ) -> Option<(String, PreparedPick)> {
        if self.busy_op.is_some()
            || self.loading
            || self.load_error.is_some()
            || self.work_pending != 0
        {
            return None;
        }
        let view = self.diff.as_ref()?;
        let (DiffKey::Work(file), Some(Ok(data))) = (&view.key, &view.data) else {
            return None;
        };
        if view.encrypted.enabled || view.request != view.data_request || !data.partial {
            return None;
        }
        let patch = diff::partial_patch(&data.header, &data.lines, lines, pick)?;
        let n = lines.len();
        let label = format!(
            "{} {n} line{} of {}",
            pick.verb(),
            if n == 1 { "" } else { "s" },
            file.path
        );
        let prepared = PreparedPick {
            path: self.path.clone(),
            read: self.work_read,
            epoch: self.work_epoch,
            key: view.key.clone(),
            request: view.request,
            pick,
            preparing: crate::i18n::message(
                "repo-core-0166",
                &[(
                    "label",
                    crate::repo::messages::display_operation(&label).into(),
                )],
            ),
            label,
            started: Instant::now(),
        };
        self.busy_op = Some(prepared.preparing.clone());
        self.op_started = Some(prepared.started);
        Some((patch, prepared))
    }

    /// Complete the same preparation for mouse and keyboard actions. A pending or failed
    /// full read keeps retained diff/status identities, so those alone are not sufficient.
    pub(in crate::repo) fn picked_prepared(
        &mut self,
        prepared: PreparedPick,
        saved: Result<String, String>,
        ctx: &egui::Context,
    ) {
        if self.busy_op.as_ref() != Some(&prepared.preparing)
            || self.op_started != Some(prepared.started)
        {
            return;
        }
        self.busy_op = None;
        let current = self.diff.as_ref().is_some_and(|view| {
            !view.encrypted.enabled
                && view.key == prepared.key
                && view.request == prepared.request
                && view.data_request == view.request
        });
        if self.path != prepared.path
            || self.work_read != prepared.read
            || self.work_epoch != prepared.epoch
            || self.work_pending != 0
            || self.loading
            || self.load_error.is_some()
            || !current
        {
            self.status = Some(crate::repo::Notice::plain((
                crate::i18n::text("repo-core-0167").to_owned(),
                true,
            )));
            self.busy_op_released(false, ctx);
            return;
        }
        self.apply_picked(prepared.pick, &prepared.label, saved, ctx);
        // Nothing to do once the patch went on to be applied (that operation holds the slot).
        // When it did not, the reason is not always in the status line: what waited runs.
        self.busy_op_released(true, ctx);
    }

    /// Applies the patch of lines picked, saved at `saved` (see [`Self::pick_lines`]).
    pub(in crate::repo) fn apply_picked(
        &mut self,
        pick: diff::Pick,
        label: &str,
        saved: Result<String, String>,
        ctx: &egui::Context,
    ) {
        let patch = match saved {
            Ok(p) => p,
            Err(e) => {
                self.status = Some(crate::repo::Notice::plain((e, true)));
                return;
            }
        };
        let (steps, undo) = picked_patch_steps(pick, &patch);
        let kind = match undo {
            Undo::None => OpKind::plain(),
            undo => OpKind::Normal(undo, self.refs.head.clone()),
        };
        self.run_prepared(
            label,
            &crate::i18n::message(
                "repo-core-0169",
                &[(
                    "label",
                    crate::repo::messages::display_operation(label).into(),
                )],
            ),
            steps,
            Refresh::Status,
            kind,
            ctx,
        );
    }
}

/// Applying the patch file `patch` as `pick` says. Only discarding is undone: applying the same
/// patch forward brings the lines back.
fn picked_patch_steps(pick: diff::Pick, patch: &str) -> (Vec<Vec<String>>, Undo) {
    let steps = crate::repo::operations::git_op(&[pick.args(), &[patch]].concat());
    let undo = if pick == diff::Pick::Discard {
        Undo::Custom {
            undo: crate::repo::operations::git_op(&["apply", patch]),
            redo: steps.clone(),
        }
    } else {
        Undo::None
    };
    (steps, undo)
}

#[cfg(test)]
#[path = "partial_patch_argv_tests.rs"]
mod argv_tests;
