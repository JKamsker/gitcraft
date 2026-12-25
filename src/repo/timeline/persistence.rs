//! Timeline saves and release of stale keeper refs.

use super::*;

impl RepoTab {
    /// Writes the timeline to disk in the background (not over a file that couldn't be read).
    pub(in crate::repo) fn save_timeline(&mut self, ctx: &egui::Context) {
        if !self.timeline.loaded || self.timeline.read_only {
            return;
        }
        let Some(file) = store::ask(&self.path, Saved::of(&self.timeline, &self.path)) else {
            return;
        };
        // Not in the tab's scope: closing or suspending the tab now would drop a write still
        // queued, and the undo of the operation just recorded with it.
        let mut tx = self.tx.clone();
        tx.cancel = crate::tasks::Cancellation::default();
        self.then_or_on(
            Some(tx),
            ctx,
            false,
            Err,
            move || store::write_asked(&file),
            |tab, result, _| {
                if let Err(e) = result {
                    tab.timeline_error = Some(e);
                }
            },
        );
    }

    /// Writes the timelines still asked for when gitcraft quits. Called as the window closes and
    /// again once the workers have ended, for a write asked for in between.
    pub(crate) fn finish_timelines() {
        store::write_all_asked();
    }

    /// Lets go, in the background, of the commits of the entries forgotten.
    pub(in crate::repo) fn release_dropped(&mut self, ctx: &egui::Context) {
        let ids = std::mem::take(&mut self.timeline.dropped);
        if ids.is_empty() {
            return;
        }
        let (path, key) = (self.path.clone(), store::key(&self.path));
        self.then(
            ctx,
            move || snapshot::release(&path, &key, &ids),
            |tab, result, _| {
                if let Err(e) = result {
                    tab.timeline_error = Some(crate::i18n::message(
                        "repo-workflows-timeline-release-dropped-005d7b4f",
                        &[("e", (e).clone().into())],
                    ));
                }
            },
        );
    }

    /// Lets go of refs kept for entries no longer in the timeline, and keeps the commits of
    /// those that have none yet.
    pub(in crate::repo::timeline::tab) fn match_kept_refs(&mut self, ctx: &egui::Context) {
        let (entries, newest) = (self.timeline.entries.clone(), self.timeline.next_id);
        let (path, key) = (self.path.clone(), store::key(&self.path));
        // Lost, no ref was made; they are matched again when the timeline is next loaded.
        self.then_or(
            ctx,
            false,
            |_| Vec::new(),
            move || {
                let _ = snapshot::match_refs(&path, &key, &entries, newest);
                entries.into_iter().map(|e| e.id).collect::<Vec<_>>()
            },
            |tab, ids, ctx| {
                // Forgotten meanwhile: its ref may have been made after it was let go of.
                let timeline = &mut tab.timeline;
                let gone = ids.into_iter().filter(|id| timeline.get(*id).is_none());
                let gone: Vec<u64> = gone.collect();
                timeline.dropped.extend(gone);
                tab.release_dropped(ctx);
            },
        );
    }
}
