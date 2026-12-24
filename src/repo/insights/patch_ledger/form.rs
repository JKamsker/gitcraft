//! Writing an entry of the ledger.

use egui::{Align, RichText, Ui};

use super::words::status_word;
use super::{Act, Form, State, act};
use crate::i18n::text;
use crate::insights::patch_ledger::Status;
use crate::repo::Action;
use crate::repo::insights::common;
use crate::theme::Tokens;

/// The form, when an entry is being written; and why the last change wasn't saved.
pub(super) fn show(
    ui: &mut Ui,
    state: &mut State,
    form: &mut Option<Form>,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    // Opened from further down the page, it would be out of sight.
    let reveal = std::mem::take(&mut state.reveal);
    if reveal {
        ui.scroll_to_cursor(Some(Align::TOP));
    }
    if let Some(why) = &state.refused {
        ui.label(RichText::new(why).color(t.danger));
    }
    let busy = state.saving || state.read.loading || state.read.ready().is_none();
    let Some(Form { entry, .. }) = form else {
        return;
    };
    let heading = if entry.id == 0 {
        "patch-ledger-form-new"
    } else {
        "patch-ledger-form-edit"
    };
    common::heading(ui, text(heading));
    egui::Grid::new("patch-ledger-form")
        .num_columns(2)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            for (value, label, hint) in [
                (
                    &mut entry.purpose,
                    "patch-ledger-purpose",
                    "patch-ledger-purpose-hint",
                ),
                (
                    &mut entry.commit,
                    "patch-ledger-commit",
                    "patch-ledger-commit-hint",
                ),
                (
                    &mut entry.link,
                    "patch-ledger-link",
                    "patch-ledger-link-hint",
                ),
                (
                    &mut entry.test,
                    "patch-ledger-test",
                    "patch-ledger-test-hint",
                ),
            ] {
                let said = ui.label(text(label));
                // An id of its own: what comes and goes above it doesn't take the keyboard away.
                let field = ui
                    .add_enabled(
                        !state.saving,
                        egui::TextEdit::singleline(value)
                            .id_salt(label)
                            .hint_text(text(hint))
                            .desired_width(420.0),
                    )
                    .labelled_by(said.id);
                if reveal && state.refused.is_none() && label == "patch-ledger-purpose" {
                    field.request_focus();
                }
                ui.end_row();
            }
            ui.label(text("patch-ledger-status"));
            ui.add_enabled_ui(!state.saving, |ui| {
                ui.set_min_height(ui.spacing().interact_size.y);
                ui.horizontal(|ui| {
                    for status in Status::ALL {
                        ui.selectable_value(&mut entry.status, status, status_word(status));
                    }
                });
            });
            ui.end_row();
        });
    let whole = !entry.purpose.trim().is_empty() && !entry.commit.trim().is_empty();
    let id = entry.id;
    ui.horizontal(|ui| {
        let save = egui::Button::new(text("patch-ledger-save"));
        if ui
            .add_enabled(whole && !busy, save)
            .on_disabled_hover_text(text("patch-ledger-save-needs"))
            .clicked()
        {
            acts.push(act(Act::Save));
        }
        if ui.button(text("patch-ledger-cancel")).clicked() {
            acts.push(act(Act::Cancel));
        }
        if id != 0 && ui.button(text("patch-ledger-remove")).clicked() {
            acts.push(act(Act::AskRemove(id)));
        }
    });
}
