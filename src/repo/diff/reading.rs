//! How the tab reads diffs (#194): as the changes, the whole file, rendered Markdown or a
//! rich view, and whether whitespace counts. One reading at a time: the transitions here turn
//! the others off, so a feature that needs the plain changes asks for them instead of
//! resetting each switch. The syntax comparison's one worker slot is here too.

use super::rich::RichKind;

#[derive(Default)]
pub(in crate::repo) struct Reading {
    ignore_ws: bool,
    /// Diffs show the whole file instead of the changes.
    as_file: bool,
    /// Markdown files show rendered in diffs (their changes, or the file).
    rendered: bool,
    /// Diffs show as this rich view, for the files it reads.
    rich: Option<RichKind>,
    /// The file a rich view was turned on for that only its contents offer (an API document
    /// not named like one): the view applies to it, and its button shows on it.
    rich_for: Option<String>,
}

impl Reading {
    pub(in crate::repo) fn ignores_whitespace(&self) -> bool {
        self.ignore_ws
    }

    pub(in crate::repo) fn as_file(&self) -> bool {
        self.as_file
    }

    pub(in crate::repo) fn rendered(&self) -> bool {
        self.rendered
    }

    /// The rich view turned on, whatever file is open.
    pub(in crate::repo) fn rich(&self) -> Option<RichKind> {
        self.rich
    }

    /// Whether a rich view was turned on for `path` itself.
    pub(super) fn rich_chosen_for(&self, path: &str) -> bool {
        self.rich_for.as_deref() == Some(path)
    }

    pub(in crate::repo) fn ignore_whitespace(&mut self, on: bool) {
        self.ignore_ws = on;
    }

    /// The changes as lines: no file, rendering or rich view in their place.
    pub(super) fn show_lines(&mut self) {
        self.rich = None;
        self.show_changes();
    }

    /// The changes rather than the file or its rendering. A rich view turned on stays on.
    pub(in crate::repo) fn show_changes(&mut self) {
        self.as_file = false;
        self.rendered = false;
    }

    /// The whole file, over whatever else is on, or what was under it again.
    pub(in crate::repo) fn show_file(&mut self, on: bool) {
        self.as_file = on;
    }

    pub(in crate::repo) fn show_rendered(&mut self, on: bool) {
        self.rendered = on;
        if on {
            self.rich = None;
        }
    }

    pub(super) fn show_rich(&mut self, kind: Option<RichKind>) {
        self.rich = kind;
        if kind.is_some() {
            self.show_changes();
        }
    }

    /// The rich view on was turned on for `path`, whose name doesn't offer it.
    pub(super) fn choose_rich_for(&mut self, path: &str) {
        self.rich_for = Some(path.to_owned());
    }
}

/// One syntax comparison runs at a time across the diffs shown, and at most one more, the
/// latest, waits for it.
#[derive(Default)]
pub(in crate::repo) struct StructuralSlot {
    running: Option<(u64, u64)>,
    waiting: bool,
}

impl StructuralSlot {
    /// Takes the slot for `ids`; when it is taken, a reading waits for it instead.
    pub(super) fn claim(&mut self, ids: (u64, u64)) {
        self.running = Some(ids);
        self.waiting = false;
    }

    /// Whether a comparison runs, in which case another is wanted after it.
    pub(super) fn wait_if_busy(&mut self) -> bool {
        self.waiting |= self.running.is_some();
        self.running.is_some()
    }

    /// The comparison `ids` ended: whether another was wanted meanwhile. `None` for one that
    /// isn't the one running, whose answer is dropped.
    pub(super) fn ended(&mut self, ids: (u64, u64)) -> Option<bool> {
        if self.running != Some(ids) {
            return None;
        }
        self.running = None;
        Some(std::mem::take(&mut self.waiting))
    }

    /// The answers on their way are lost (the tab was suspended).
    pub(in crate::repo) fn answers_lost(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    pub(in crate::repo) fn occupied(ids: (u64, u64), waiting: bool) -> Self {
        Self {
            running: Some(ids),
            waiting,
        }
    }

    #[cfg(test)]
    pub(in crate::repo) fn state(&self) -> (Option<(u64, u64)>, bool) {
        (self.running, self.waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_reading_replaces_another() {
        let mut reading = Reading::default();
        reading.show_file(true);
        reading.show_rendered(true);
        reading.show_rich(Some(RichKind::Deps));
        assert!(!reading.as_file() && !reading.rendered());
        reading.show_rendered(true);
        assert_eq!(reading.rich(), None);
        reading.show_rich(Some(RichKind::Deps));
        reading.show_file(true);
        assert_eq!(reading.rich(), Some(RichKind::Deps), "back under the file");
        reading.ignore_whitespace(true);
        reading.show_lines();
        assert!(!reading.as_file() && !reading.rendered() && reading.rich().is_none());
        assert!(reading.ignores_whitespace(), "not a reading of its own");
    }

    #[test]
    fn a_stale_comparison_neither_frees_the_slot_nor_starts_another() {
        let mut slot = StructuralSlot::default();
        assert!(!slot.wait_if_busy());
        slot.claim((1, 1));
        assert!(slot.wait_if_busy());
        assert_eq!(slot.ended((1, 0)), None);
        assert_eq!(slot.ended((1, 1)), Some(true));
        assert_eq!(slot.state(), (None, false));
        slot.claim((2, 1));
        slot.answers_lost();
        assert_eq!(slot.ended((2, 1)), None);
    }
}
