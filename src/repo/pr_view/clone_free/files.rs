//! The list of files the pull request changes, a page of them at a time.

use egui::Ui;

use super::{CloneFreeReview, Intent, say};
use crate::i18n::{message, text};
use crate::repo::detail::files_header;
use crate::repo::widgets::{ROW_H, RowExtra, file_row};
use crate::spinner::Spinner;

impl CloneFreeReview {
    pub(super) fn file_list(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        // The header counts those listed: say so while that isn't all of them.
        let more = (self.left_out() > 0).then(|| self.more_note());
        files_header(ui, &self.files.files, more.as_deref());
        let ctx = ui.ctx().clone();
        let loading = self.waits(|ask| matches!(ask, super::work::Ask::Files(_)));
        egui::Panel::bottom("clone_free_more_files")
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)))
            .show_separator_line(false)
            .show(ui, |ui| {
                if loading {
                    ui.add(Spinner::new());
                } else if let Some(error) = &self.files_error {
                    match say::show(ui, error, intent) {
                        Some(say::Remedy::Again) => self.more_files(&ctx),
                        Some(say::Remedy::Reload) => self.reload(&ctx),
                        None => {}
                    }
                } else if self.next.is_some() {
                    if ui.button(self.more_label()).clicked() {
                        self.more_files(&ctx);
                    }
                } else if self.left_out() > 0 {
                    ui.weak(message(
                        "clone-free-files-left-out",
                        &[("count", self.left_out().into())],
                    ));
                } else if self.files.files.is_empty() {
                    ui.weak(text("clone-free-no-files"));
                }
            });
        let mut picked = None;
        egui::ScrollArea::vertical()
            .id_salt("clone-free-files")
            .auto_shrink(false)
            .show_rows(ui, ROW_H, self.files.files.len(), |ui, range| {
                for file in self.files.files.get(range).unwrap_or_default() {
                    let row = file_row(
                        ui,
                        file.status,
                        &file.path,
                        file.old_path.as_deref(),
                        None,
                        self.open.as_deref() == Some(file.path.as_str()),
                        RowExtra::Stats(file.added, file.removed),
                    );
                    if row.row.clicked() {
                        picked = Some(file.path.clone());
                    }
                }
            });
        if let Some(path) = picked {
            self.open_file(&path, None);
        }
    }

    /// The files the pull request changes that aren't listed (yet).
    fn left_out(&self) -> u64 {
        let all = self.details.as_ref().map_or(0, |d| d.changed_files);
        all.saturating_sub(self.files.files.len() as u64)
    }

    fn more_note(&self) -> String {
        let all = self.details.as_ref().map_or(0, |d| d.changed_files);
        message("clone-free-files-listed", &[("count", all.into())])
    }

    fn more_label(&self) -> String {
        message(
            "clone-free-more-files",
            &[("count", self.left_out().into())],
        )
    }
}
