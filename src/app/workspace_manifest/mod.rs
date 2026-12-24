//! A workspace's commits as a file, and such a file opened: _Pin to a manifest…_ on a
//! workspace's card, and _Open a manifest…_ beside the workspaces' heading (see
//! [`crate::across::manifest`]). What is read and made is done in the background.

mod opening;
mod pinning;
mod view;

use egui::Stroke;

use super::App;
use crate::theme::Tokens;

use opening::Opening;
use pinning::Pinning;

/// The dialog open, one at a time.
pub(super) enum ManifestDialog {
    Pin(Pinning),
    Open(Opening),
}

impl App {
    /// Reads what the repositories of the workspace at `index` have checked out, to be saved.
    pub(super) fn pin_workspace(&mut self, index: usize, ctx: &egui::Context) {
        if let Some(workspace) = self.workspaces.list.get(index) {
            let mut pinning = Pinning::new(workspace);
            pinning.read(ctx);
            self.manifest = Some(ManifestDialog::Pin(pinning));
        }
    }

    /// Asks for a manifest and looks for its repositories among those known here.
    pub(super) fn browse_manifest(&mut self, ctx: &egui::Context) {
        let picked = rfd::FileDialog::new()
            .set_title(crate::i18n::text("workspace-manifest-open-title"))
            .add_filter(crate::i18n::text("workspace-manifest-filter"), &["json"])
            .pick_file();
        if let Some(file) = picked {
            self.open_manifest(&file, ctx);
        }
    }

    fn open_manifest(&mut self, file: &std::path::Path, ctx: &egui::Context) {
        // A worktree is added where its repository is; only this computer's folders are.
        let mut known = self.known_repos();
        known.retain(|repo| !crate::remote::is_remote(repo));
        let mut opening = Opening::new(file, known);
        opening.resolve(ctx);
        self.manifest = Some(ManifestDialog::Open(opening));
    }

    pub(super) fn manifest_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.manifest else {
            return;
        };
        let (busy, working) = match dialog {
            ManifestDialog::Pin(pinning) => {
                pinning.poll();
                (pinning.is_reading(), false)
            }
            ManifestDialog::Open(opening) => {
                opening.poll();
                (opening.busy(), opening.creating())
            }
        };
        if busy {
            // The last answer comes just before the end of the job, which wakes nobody.
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let t = Tokens::get(ctx);
        let frame = egui::Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(1.0, t.field_border))
            .corner_radius(t.radius_lg)
            .inner_margin(egui::Margin::same(18))
            .shadow(ctx.global_style().visuals.window_shadow);
        let shown = egui::Modal::new(egui::Id::new("workspace-manifest"))
            .frame(frame)
            .backdrop_color(egui::Color32::from_black_alpha(110))
            .show(ctx, |ui| {
                ui.set_width(600.0);
                match dialog {
                    ManifestDialog::Pin(pinning) => view::pin(ui, pinning, &t),
                    ManifestDialog::Open(opening) => view::open(ui, opening, &t),
                }
            });
        let close = shown.inner || shown.should_close();
        if let ManifestDialog::Open(opening) = dialog {
            opening.keep(&mut self.workspaces);
        }
        // What is being made is seen to its end: its folders go in the workspace then.
        if close && !working {
            self.manifest = None;
        }
    }
}

#[cfg(test)]
mod tests;
