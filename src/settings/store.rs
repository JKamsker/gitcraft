//! The settings in use, kept in the egui context so every part of the window can read them.

use super::{HistoryMap, Settings, profiles};

pub(super) fn id() -> egui::Id {
    egui::Id::new("gitcraft-settings")
}

impl Settings {
    pub fn get(ctx: &egui::Context) -> Settings {
        ctx.data(|d| d.get_temp::<Settings>(id()))
            .unwrap_or_default()
    }

    /// `read` gets the settings without the copy [`Self::get`] makes. It must not ask `ctx`
    /// for anything: its data is locked meanwhile.
    pub(crate) fn with<T>(ctx: &egui::Context, read: impl FnOnce(&Settings) -> T) -> T {
        ctx.data_mut(|d| read(d.get_temp_mut_or_default::<Settings>(id())))
    }

    /// Read just the history map's size without cloning the settings every frame.
    pub(crate) fn history_map(ctx: &egui::Context) -> HistoryMap {
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Settings>(id()).history_map)
    }

    /// Read just the pill shortening preference without cloning the settings for every pill.
    pub(crate) fn branch_names_keep_end(ctx: &egui::Context) -> bool {
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Settings>(id())
                .branch_names_keep_end
        })
    }

    /// Puts these settings in place for a test, without what `set` does around them (the
    /// zoom, the profile's git config, which are the whole process's).
    #[cfg(test)]
    pub(crate) fn put_for_test(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(id(), self.clone()));
    }

    pub fn set(&self, ctx: &egui::Context) {
        if crate::i18n::set_language(&self.language) {
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(id(), self.clone()));
        ctx.set_zoom_factor(self.ui_scale.clamp(0.7, 2.0));
        crate::vscode_theme::set_enabled(self.vscode_colors);
        profiles::apply(&self.profile());
    }
}
