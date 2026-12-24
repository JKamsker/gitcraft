//! The end of the task context window: where this branch's context came from when the branch was
//! renamed, and the contexts whose branch is gone, each to be taken over by this branch or
//! removed. None is ever removed by itself: a deleted branch can come back.

use egui::{RichText, Ui};

use super::store::Saved;
use super::view::Tone;
use super::{Draft, Read, TaskAct, Window, refname, short_name};
use crate::repo::Action;
use crate::theme::Tokens;

impl Window {
    /// Whether another branch's context can become this branch's: it has none, nothing is
    /// typed that would be lost, and nothing is under way.
    pub(super) fn adopts(&self) -> bool {
        let none_saved = matches!(
            &self.read,
            Some(Ok(Read {
                saved: Ok(None),
                ..
            }))
        );
        let untouched = self.draft == Draft::default() && self.new_pin.trim().is_empty();
        none_saved && untouched && self.pending.is_none() && !self.unavailable
    }

    /// What the branch was called when its context was saved, if that was just moved here.
    pub(super) fn renamed_from(&self) -> Option<&str> {
        let Some(Ok(read)) = &self.read else {
            return None;
        };
        let here = refname(&self.branch);
        (read.followed.moved.iter())
            .find(|(_, to)| *to == here)
            .map(|(from, _)| short_name(from))
    }
}

/// The contexts whose branch is gone, folded in until asked for; nothing when there are none.
pub(super) fn show(ui: &mut Ui, window: &Window, acts: &mut Vec<Action>) {
    let Some(Ok(read)) = &window.read else {
        return;
    };
    let leftovers = &read.followed.leftovers;
    if leftovers.is_empty() {
        return;
    }
    ui.add_space(8.0);
    let title = crate::i18n::message(
        "task-context-leftovers",
        &[("count", leftovers.len().into())],
    );
    egui::CollapsingHeader::new(title)
        .id_salt("task-context-leftovers")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .show(ui, |ui| {
                    for saved in leftovers {
                        row(ui, window, saved, acts);
                    }
                });
        });
}

fn row(ui: &mut Ui, window: &Window, saved: &Saved, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.monospace(short_name(&saved.refname));
        let when = crate::git::relative_time(saved.saved, super::now());
        ui.label(RichText::new(when).color(t.text_faint));
        let adopt = egui::Button::new(crate::i18n::text("task-context-adopt")).small();
        let adopt = (ui.add_enabled(window.adopts(), adopt))
            .on_hover_text(crate::i18n::text("task-context-adopt-tip"))
            .on_disabled_hover_text(crate::i18n::text("task-context-adopt-occupied"));
        if adopt.clicked() {
            acts.push(Action::TaskContext(TaskAct::Adopt(saved.refname.clone())));
        }
        let remove = egui::Button::new(crate::i18n::text("task-context-remove")).small();
        if ui.add_enabled(window.pending.is_none(), remove).clicked() {
            acts.push(Action::TaskContext(TaskAct::Discard(saved.refname.clone())));
        }
    });
    if let Some(step) = saved.task.next_step.lines().next() {
        ui.add(egui::Label::new(RichText::new(step).color(t.text_dim)).truncate());
    }
}

/// The line that says the context came along with the branch's rename.
pub(super) fn renamed_line(window: &Window) -> Option<(String, Tone)> {
    let from = window.renamed_from()?.to_owned();
    let text = crate::i18n::message("task-context-renamed", &[("from", from.into())]);
    Some((text, Tone::Plain))
}
