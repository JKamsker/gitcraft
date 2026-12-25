//! Showing a commit in the graph, for the features that lead to one (#194): which row is
//! selected, which one is scrolled to, and that going there is a step back and forward can
//! undo. They call these instead of writing the selection themselves.
//!
//! A click, a key or a link in a view asks through an [`Action`](crate::repo::Action)
//! instead; these are for a feature that is already carrying one out.

use crate::repo::RepoTab;

impl RepoTab {
    /// Selects `row` as a click would, and scrolls the graph to it.
    pub(in crate::repo) fn reveal_row(&mut self, row: usize, ctx: &egui::Context) {
        self.select(row, ctx);
        self.scroll_to = Some(row);
    }

    /// Scrolls the graph to `row`, whatever is selected. `None` scrolls nowhere, taking back
    /// a scroll not done yet.
    pub(in crate::repo) fn scroll_to_row(&mut self, row: Option<usize>) {
        self.scroll_to = row;
    }

    /// The graph has less room now: the selected row stays in view, unless it is already on
    /// its way to another.
    pub(in crate::repo) fn keep_selected_in_view(&mut self) {
        self.scroll_to = self.scroll_to.or(self.selected);
    }

    /// The row the graph is to scroll to, asked once.
    pub(in crate::repo) fn take_row_to_scroll_to(&mut self) -> Option<usize> {
        self.scroll_to.take()
    }

    /// Going to what is shown next is a step of its own, back and forward, and ends a link
    /// still paging the history toward its target.
    pub(in crate::repo) fn start_navigation_step(&mut self) {
        self.nav_jump = true;
        self.pending_goto = None;
    }

    /// Marks the commit `hash` in the graph, when it is there, without reading its details:
    /// what is shown beside the graph is not that commit's (a comparison ending at it).
    pub(in crate::repo) fn mark_commit(&mut self, hash: &str) {
        if let Some(row) = self.index.get(hash).copied() {
            self.selected = Some(row);
            self.scroll_to = Some(row);
        }
        self.stash_view = None;
    }

    /// The details shown are no stash's anymore, whichever row is selected next.
    pub(in crate::repo) fn leave_stash(&mut self) {
        self.stash_view = None;
    }

    /// Selects no row: what is shown is a commit the graph doesn't have.
    pub(in crate::repo) fn select_no_row(&mut self) {
        self.selected = None;
        self.stash_view = None;
    }

    /// Selects the row of the commit `hash` again after the rows changed under it, if it
    /// still has one. Nothing is read: it is the commit already shown.
    pub(in crate::repo) fn follow_selected(&mut self, hash: Option<&str>) {
        self.selected = hash.and_then(|hash| self.index.get(hash).copied());
    }

    /// Puts back the selected `row` once other rows, drawn for a while in place of the
    /// graph's, are gone.
    pub(in crate::repo) fn restore_selected_row(&mut self, row: Option<usize>) {
        self.selected = row;
    }
}

#[cfg(test)]
#[path = "reveal_tests.rs"]
mod tests;
