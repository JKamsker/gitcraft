//! What the palette and a commit's menu offer of the lane.

use super::*;

impl RepoTab {
    /// The palette's entries for the lane.
    pub(in crate::repo) fn test_palette_items(&self) -> Vec<(String, String, Action)> {
        let item = |label: &str, action| {
            (
                label.to_owned(),
                crate::i18n::text("repo-workflows-test_lane-test-palette-items-a7530fc4")
                    .to_owned(),
                action,
            )
        };
        let mut items = Vec::new();
        if self.test_lane.running() {
            items.push(item(
                crate::i18n::text("repo-workflows-test_lane-test-palette-items-e30e705a"),
                Action::TestLane(LaneAct::Stop),
            ));
        } else if !self.refs.head.is_empty() {
            items.push(item(
                crate::i18n::text("repo-workflows-test_lane-test-palette-items-8e8e56f9"),
                self.test_dialog(None),
            ));
        }
        items.extend(self.generator_palette_item());
        items
    }

    /// The commit menu's entry: test the commits up to `hash`.
    pub(in crate::repo) fn test_menu_items(
        &self,
        ui: &mut egui::Ui,
        hash: &str,
        acts: &mut Vec<Action>,
    ) {
        let running = self.test_lane.running();
        if crate::menu_item::MenuItem::new(crate::i18n::text(
            "repo-workflows-test_lane-test-menu-items-8bbd923c",
        ))
        .icon("command")
        .refused(running.then_some(crate::i18n::text(
            "repo-workflows-test_lane-test-menu-items-d589fd6f",
        )))
        .show(ui)
        .on_hover_text(crate::i18n::text(
            "repo-workflows-test_lane-test-menu-items-fff40573",
        ))
        .on_disabled_hover_text(crate::i18n::text(
            "repo-workflows-test_lane-test-menu-items-d589fd6f",
        ))
        .clicked()
        {
            acts.push(self.test_dialog(Some(hash)));
            ui.close();
        }
    }
}
