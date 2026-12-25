//! Choosing a branch in a view: the one checked out, the local ones and the remotes' ones; and
//! where one is now, for telling that it moved.

use egui::Ui;

use crate::repo::RepoTab;

impl RepoTab {
    /// Every branch, as a full ref: `HEAD`, then the local ones, then the remotes'.
    pub(super) fn insight_branches(&self) -> Vec<String> {
        let local = self.refs.local.iter();
        let remote = self.refs.remotes.iter().flat_map(|(_, list)| list);
        std::iter::once("HEAD".to_owned())
            .chain(local.map(|b| format!("refs/heads/{}", b.name)))
            .chain(remote.map(|b| format!("refs/remotes/{}", b.name)))
            .collect()
    }

    /// Where the branches are as far as the tab knows, by their short names, `HEAD` too; empty
    /// before it read them.
    pub(super) fn insight_tips(&self) -> std::collections::HashMap<String, String> {
        let remote = self.refs.remotes.iter().flat_map(|(_, list)| list);
        let mut tips: std::collections::HashMap<String, String> = remote
            .chain(&self.refs.local)
            .map(|b| (b.name.clone(), b.target.clone()))
            .collect();
        if !self.refs.head.is_empty() {
            tips.insert("HEAD".to_owned(), self.refs.head.clone());
        }
        tips
    }
}

/// A menu of `branches`, `shown` being what it says now: the branch picked, if one was.
pub(super) fn picker(
    ui: &mut Ui,
    salt: &str,
    label: &'static str,
    branches: &[String],
    chosen: Option<&str>,
    shown: &str,
) -> Option<String> {
    let mut picked = None;
    let menu = egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .width(200.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            for name in branches {
                let on = chosen == Some(name.as_str());
                let label = crate::git::short_ref(name);
                if ui.selectable_label(on, label).clicked() && !on {
                    picked = Some(name.clone());
                }
            }
        });
    menu.response.on_hover_text(label);
    picked
}
