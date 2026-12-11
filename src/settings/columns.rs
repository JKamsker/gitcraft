//! The graph's columns: their first widths, and the changes that touch several of them.

use super::Settings;

/// The refs column's first width; while it is this, the column fits the visible refs.
pub(crate) const DEFAULT_REFS_WIDTH: f32 = 280.0;

/// Localized prose for the compact graph setting.
pub fn compact_tip() -> &'static str {
    crate::i18n::text("interaction-settings-compact-tip")
}

impl Settings {
    /// Older settings with a custom ref width keep that explicit preference.
    pub(crate) fn fit_visible_refs(&self) -> bool {
        self.auto_refs_width && self.refs_width == DEFAULT_REFS_WIDTH
    }

    /// Gives the graph's columns their first widths back; which of them show stays.
    pub fn reset_columns(&mut self) {
        let fresh = Settings::default();
        self.refs_width = fresh.refs_width;
        self.auto_refs_width = fresh.auto_refs_width;
        self.graph_width = fresh.graph_width;
        self.author_width = fresh.author_width;
        self.when_width = fresh.when_width;
        self.date_width = fresh.date_width;
        self.hash_width = fresh.hash_width;
        self.last_resized = fresh.last_resized;
        self.column_push = fresh.column_push;
        self.description_space = fresh.description_space;
    }

    /// Puts the graph's lanes closer together or back apart. The graph column then fits them
    /// again, or it would stay as wide.
    pub fn set_compact_graph(&mut self, compact: bool) {
        self.compact_graph = compact;
        self.graph_width = 0.0;
    }
}
