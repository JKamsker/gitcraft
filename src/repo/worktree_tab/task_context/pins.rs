//! The task context window's pinned paths: each with what became of it since the context was
//! saved (renamed, missing, not committed yet) and what can be done with it (open it at the
//! branch's tip, edit it, follow its rename, unpin it), and the field that pins another.

use std::path::PathBuf;

use egui::Ui;

use super::Window;
use super::check::{Freshness, Pin};
use super::view::Tone;
use crate::git::investigations::dossier::Seed;
use crate::repo::Action;

/// What the window says about a pinned path, if anything.
pub(super) fn pin_note(pin: &Pin) -> Option<(String, Tone)> {
    match pin {
        Pin::Committed { .. } | Pin::Unknown => None,
        Pin::Uncommitted => Some((
            crate::i18n::text("task-context-pin-uncommitted").into(),
            Tone::Plain,
        )),
        Pin::Renamed(to) => Some((
            crate::i18n::message("task-context-pin-renamed", &[("to", to.clone().into())]),
            Tone::Warning,
        )),
        Pin::Missing => Some((
            crate::i18n::text("task-context-pin-missing").into(),
            Tone::Danger,
        )),
    }
}

/// The pinned paths: each with what became of it and what can be done with it, and a field to
/// pin another.
pub(super) fn show(
    ui: &mut Ui,
    window: &mut Window,
    fresh: Option<&Freshness>,
    here: bool,
    acts: &mut Vec<Action>,
    say: &dyn Fn(&mut Ui, &str, Tone),
) {
    ui.label(crate::i18n::text("task-context-pins"));
    let tip = fresh.and_then(|f| f.tip.clone());
    let mut remove = None;
    let mut rename = None;
    for (i, path) in window.draft.pins.iter().enumerate() {
        let state = fresh.and_then(|f| f.pins.iter().find(|(p, _)| p == path).map(|(_, s)| s));
        ui.horizontal(|ui| {
            ui.monospace(path);
            if let (Some(Pin::Committed { file: true }), Some(tip)) = (state, &tip)
                && ui
                    .small_button(crate::i18n::text("task-context-pin-open"))
                    .clicked()
            {
                acts.push(Action::OpenPinnedFileLine(Seed {
                    commit: tip.clone(),
                    path: path.clone(),
                    line: 1,
                }));
            }
            let there = matches!(state, Some(Pin::Committed { .. } | Pin::Uncommitted));
            if here
                && there
                && ui
                    .small_button(crate::i18n::text("task-context-pin-edit"))
                    .clicked()
            {
                acts.push(Action::OpenInEditor(PathBuf::from(path)));
            }
            if let Some(Pin::Renamed(to)) = state
                && ui
                    .small_button(crate::i18n::text("task-context-pin-follow"))
                    .clicked()
            {
                rename = Some((i, to.clone()));
            }
            if ui
                .small_button(crate::i18n::text("task-context-pin-remove"))
                .clicked()
            {
                remove = Some(i);
            }
        });
        if let Some((note, tone)) = state.and_then(pin_note) {
            say(ui, &note, tone);
        }
    }
    if let Some((i, to)) = rename {
        window.draft.pins[i] = to;
    }
    if let Some(i) = remove {
        window.draft.pins.remove(i);
    }
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut window.new_pin)
                .id_salt("task-context-new-pin")
                .hint_text(crate::i18n::text("task-context-pin-hint"))
                .desired_width(280.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let pin = super::store::pin(&window.new_pin);
        let add = ui.add_enabled(
            pin.is_some(),
            egui::Button::new(crate::i18n::text("task-context-pin-add")),
        );
        if let Some(pin) = pin
            && (add.clicked() || entered)
        {
            if !window.draft.pins.contains(&pin) {
                window.draft.pins.push(pin);
            }
            window.new_pin.clear();
        }
    });
}
