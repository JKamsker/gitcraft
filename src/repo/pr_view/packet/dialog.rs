//! The packet's window: what the file will hold and who can read it, the lines around each
//! change, the discussions to put in, and where secrets may be.

use std::sync::atomic::Ordering;

use egui::{RichText, Ui};

use super::discussion::{self, Item};
use super::scan::Finding;
use super::{CONTEXTS, State};
use crate::i18n;
use crate::icons;
use crate::pull_request::PrDetails;
use crate::repo::RepoTab;
use crate::repo::pr_view::PrView;
use crate::repo::widgets;
use crate::theme::Tokens;

/// The places listed; the rest are counted.
const MAX_LISTED: usize = 100;

impl PrView {
    /// The button of the page's title bar, once there is all of a pull request to save.
    pub(in crate::repo::pr_view) fn packet_button(&mut self, ui: &mut Ui) {
        let tip = i18n::text("review-packet-button");
        if self.settled().is_some() && icons::small_button(ui, "arrow-down-to-line", tip).clicked()
        {
            self.packet.open = true;
        }
    }
}

impl RepoTab {
    /// Draws the window, if it is open.
    pub(in crate::repo::pr_view) fn packet_window(&mut self, ctx: &egui::Context) {
        if !self.pr_view.as_ref().is_some_and(|v| v.packet.open) {
            return;
        }
        self.read_packet(ctx);
        let Some(view) = &mut self.pr_view else {
            return;
        };
        let (mut open, mut save) = (true, false);
        egui::Window::new(i18n::text("review-packet-title"))
            .id(egui::Id::new(("review-packet", &self.path, view.number)))
            .open(&mut open)
            .default_width(520.0)
            .resizable([true, false])
            .collapsible(false)
            .show(ctx, |ui| save = body(ui, view));
        if !open || !view.packet.open {
            view.packet.close();
        } else if save {
            self.save_packet(ctx);
        }
    }
}

/// Whether to save.
fn body(ui: &mut Ui, view: &mut PrView) -> bool {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(440.0);
    let key = view.packet_key();
    // Taken out meanwhile: the rest of the view is read beside it.
    let mut packet = std::mem::take(&mut view.packet);
    let mut save = false;
    if let Some((details, files)) = view.settled() {
        let head = details.head_oid.get(..8).unwrap_or(&details.head_oid);
        ui.label(i18n::message(
            "review-packet-intro",
            &[("count", files.files.len().into())],
        ));
        let read = crate::git::relative_time(packet.read_at, crate::git::now());
        ui.label(
            RichText::new(i18n::message(
                "review-packet-as-of",
                &[("when", read.into()), ("commit", head.to_owned().into())],
            ))
            .color(t.text_dim),
        );
        ui.add_space(8.0);
        ui.colored_label(t.warning, i18n::text("review-packet-warning"));
        ui.add_space(8.0);
        context(ui, &mut packet);
        discussions(ui, details, &mut packet);
        ui.add_space(8.0);
        save = check(ui, &mut packet, key, files.files.len());
    } else {
        // The page is being read again, or that failed: the page says which.
        ui.label(i18n::text("review-packet-not-ready"));
    }
    view.packet = packet;
    save
}

fn context(ui: &mut Ui, packet: &mut State) {
    let label =
        |lines: u32| i18n::message("review-packet-context-lines", &[("count", lines.into())]);
    egui::ComboBox::from_label(i18n::text("review-packet-context"))
        .selected_text(label(packet.context))
        .show_ui(ui, |ui| {
            for lines in CONTEXTS {
                ui.selectable_value(&mut packet.context, lines, label(lines));
            }
        });
}

fn discussions(ui: &mut Ui, details: &PrDetails, packet: &mut State) {
    let t = Tokens::get(ui.ctx());
    let items: Vec<(String, Item)> = discussion::items(details)
        .map(|item| (item.key(), item))
        .collect();
    let mut changed = false;
    if !items.is_empty() {
        let shown = items
            .iter()
            .filter(|(key, _)| !packet.left_out.contains(key));
        let title = i18n::message(
            "review-packet-discussions",
            &[
                ("picked", shown.count().into()),
                ("count", items.len().into()),
            ],
        );
        egui::CollapsingHeader::new(title)
            .id_salt("review-packet-discussions")
            .show(ui, |ui| {
                changed |= ui.horizontal(|ui| pick_many(ui, &items, packet)).inner;
                egui::ScrollArea::vertical()
                    .id_salt("review-packet-items")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for (key, item) in &items {
                            changed |= pick(ui, key, *item, packet);
                        }
                    });
            });
    }
    if changed {
        packet.accepted = false;
    }
    let pending = details.extras.pending_comments().count();
    if pending > 0 {
        let text = i18n::message("review-packet-pending", &[("count", pending.into())]);
        ui.label(RichText::new(text).color(t.text_dim));
    }
}

/// Whether something was picked, as of `pick`.
fn pick_many(ui: &mut Ui, items: &[(String, Item)], packet: &mut State) -> bool {
    let keys = |out: fn(&Item) -> bool| {
        let left = items.iter().filter(move |(_, item)| out(item));
        left.map(|(key, _)| key.clone()).collect()
    };
    let mut changed = false;
    if ui.button(i18n::text("review-packet-pick-all")).clicked() {
        packet.left_out.clear();
        changed = true;
    }
    if ui.button(i18n::text("review-packet-pick-none")).clicked() {
        packet.left_out = keys(|_| true);
        changed = true;
    }
    if items.iter().any(|(_, item)| item.resolved())
        && ui.button(i18n::text("review-packet-pick-open")).clicked()
    {
        packet.left_out = keys(|item| item.resolved());
        changed = true;
    }
    changed
}

fn pick(ui: &mut Ui, key: &str, item: Item, packet: &mut State) -> bool {
    let mut picked = !packet.left_out.contains(key);
    let mut hover: String = item
        .texts()
        .next()
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect();
    if hover.is_empty() {
        hover = item.label();
    }
    let label = item.label();
    let changed = ui
        .checkbox(&mut picked, label)
        .on_hover_text(hover)
        .changed();
    if changed && picked {
        packet.left_out.remove(key);
    } else if changed {
        packet.left_out.insert(key.to_owned());
    }
    changed
}

/// What the check for secrets found, and the buttons. Whether to save.
fn check(ui: &mut Ui, packet: &mut State, key: super::Key, files: usize) -> bool {
    let t = Tokens::get(ui.ctx());
    let mut again = false;
    let mut ready = false;
    match packet.reading.as_ref().filter(|r| r.key == key) {
        None => {}
        Some(reading) => match &reading.result {
            None => {
                let done = reading.done.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    ui.add(crate::spinner::Spinner::new());
                    ui.label(i18n::message(
                        "review-packet-reading",
                        &[("done", done.into()), ("count", files.into())],
                    ));
                });
            }
            Some(Err(e)) => {
                ui.colored_label(
                    t.danger,
                    i18n::message("review-packet-read-failed", &[("error", e.clone().into())]),
                );
                again = ui.button(i18n::text("review-packet-again")).clicked();
            }
            Some(Ok(prepared)) => {
                let found: Vec<&Finding> = prepared
                    .findings
                    .iter()
                    .filter(|finding| finding.is_in(&packet.left_out))
                    .collect();
                ready = found.is_empty() || packet.accepted;
                secrets(ui, &found, &mut packet.accepted);
            }
        },
    }
    if again {
        packet.reading = None;
    }
    if let Some(error) = &packet.error {
        ui.colored_label(t.danger, error);
    }
    ui.add_space(8.0);
    buttons(ui, packet, ready)
}

fn secrets(ui: &mut Ui, found: &[&Finding], accepted: &mut bool) {
    let t = Tokens::get(ui.ctx());
    if found.is_empty() {
        ui.label(RichText::new(i18n::text("review-packet-no-secrets")).color(t.text_dim));
        return;
    }
    let count = found.len();
    ui.colored_label(
        t.danger,
        i18n::message("review-packet-secrets", &[("count", count.into())]),
    );
    egui::ScrollArea::vertical()
        .id_salt("review-packet-secrets")
        .max_height(120.0)
        .show(ui, |ui| {
            for finding in found.iter().take(MAX_LISTED) {
                ui.label(finding.place());
            }
            if count > MAX_LISTED {
                let more = count - MAX_LISTED;
                ui.label(i18n::message(
                    "review-packet-more",
                    &[("count", more.into())],
                ));
            }
        });
    ui.checkbox(accepted, i18n::text("review-packet-accept"));
}

fn buttons(ui: &mut Ui, packet: &mut State, ready: bool) -> bool {
    ui.horizontal(|ui| {
        let label = i18n::text("review-packet-save");
        let save =
            widgets::primary_button(ui, label, ready && packet.saving.is_none(), 100.0).clicked();
        if ui.button(i18n::text("review-packet-cancel")).clicked() {
            packet.open = false;
        }
        if packet.saving.is_some() {
            ui.add(crate::spinner::Spinner::new());
        }
        save
    })
    .inner
}
