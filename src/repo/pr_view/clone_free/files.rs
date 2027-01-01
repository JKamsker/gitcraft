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
        let mut acts = Vec::new();
        self.review_box(ui, intent, &mut acts);
        self.act(&ctx, acts);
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
        let mut next = None;
        let pitch = ROW_H + ui.spacing().item_spacing.y;
        let page = (ui.available_height() / pitch).floor().max(1.0);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("clone-free-files")
            .auto_shrink(false);
        let wanted = self.list_keys.take();
        if let Some(i) = wanted {
            // In sight, moving no further than that takes.
            let (row, last) = (i as f32, i as f32 + 1.0 - page);
            let top = (self.list_scroll / pitch).clamp(last.max(0.0), row);
            scroll = scroll.vertical_scroll_offset(top * pitch);
        }
        let shown = scroll.show_rows(ui, ROW_H, self.files.files.len(), |ui, range| {
            for i in range {
                let Some(file) = self.files.files.get(i) else {
                    break;
                };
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
                if wanted == Some(i) {
                    row.row.request_focus();
                }
                if row.row.has_focus() {
                    next = next.or(step(ui, &row.row, i, page as usize));
                }
            }
        });
        self.list_scroll = shown.state.offset.y;
        if let Some(i) = next {
            self.list_keys = Some(i.min(self.files.files.len().saturating_sub(1)));
            ctx.request_repaint();
        }
        if let Some(path) = picked {
            self.open_file(&path, None);
        }
    }

    /// The files the pull request changes that aren't listed (yet).
    pub(super) fn left_out(&self) -> u64 {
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

/// The row the keyboard goes to from `i`, whose `row` it is on: only the rows in sight are
/// there to go to otherwise.
fn step(ui: &Ui, row: &egui::Response, i: usize, page: usize) -> Option<usize> {
    use egui::Key;
    let arrows = egui::EventFilter {
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(row.id, arrows));
    [
        (Key::ArrowDown, i + 1),
        (Key::ArrowUp, i.saturating_sub(1)),
        (Key::PageDown, i + page),
        (Key::PageUp, i.saturating_sub(page)),
        (Key::Home, 0),
        (Key::End, usize::MAX),
    ]
    .into_iter()
    .find(|(key, _)| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, *key)))
    .map(|(_, to)| to)
}
