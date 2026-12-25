//! What the task context window says about renamed and deleted branches: where this branch's
//! context came from, what couldn't go along, and the contexts whose branch is gone, each to be
//! taken over by this branch or removed. None is ever removed by itself: a deleted branch can
//! come back.

use egui::{RichText, Ui};

use super::follow::Followed;
use super::store::Saved;
use super::view::Tone;
use super::{TaskAct, Window, refname, short_name};
use crate::repo::Action;
use crate::theme::Tokens;

impl Window {
    fn followed(&self) -> Option<&Followed> {
        self.read.as_ref()?.as_ref().ok()?.followed.as_ref().ok()
    }

    /// The context of `from` (full ref name), a branch that is gone, as the window shows it.
    pub(super) fn leftover(&self, from: &str) -> Option<Saved> {
        let mut leftovers = self.followed()?.leftovers.iter();
        leftovers.find(|saved| saved.refname == from).cloned()
    }

    /// Whether another branch's context can become this branch's: it has none, nothing is
    /// typed, and nothing is under way.
    pub(super) fn adopts(&self) -> bool {
        self.base == Ok(None) && self.untouched() && self.pending.is_none()
    }
}

/// What the window says about the renames.
pub(super) fn notes(window: &Window) -> Vec<(String, Tone)> {
    let Some(Ok(read)) = &window.read else {
        return Vec::new();
    };
    let followed = match &read.followed {
        Ok(followed) => followed,
        Err(e) => {
            let args = [("error", e.clone().into())];
            let text = crate::i18n::message("task-context-renames-unknown", &args);
            return vec![(text, Tone::Warning)];
        }
    };
    let here = refname(&window.branch);
    let mut notes = Vec::new();
    if followed.gone && read.saved == Ok(None) {
        let text = crate::i18n::text("task-context-gone-none").to_owned();
        notes.push((text, Tone::Danger));
    }
    if let Some((from, _)) = followed.moved.iter().find(|(_, to)| *to == here) {
        let args = [("from", short_name(from).to_owned().into())];
        let text = crate::i18n::message("task-context-renamed", &args);
        notes.push((text, Tone::Plain));
    } else if let Some(was) = &window.was {
        let args = [("from", was.clone().into())];
        let text = crate::i18n::message("task-context-was", &args);
        notes.push((text, Tone::Plain));
    }
    if window.differs().is_some() {
        let text = crate::i18n::text("task-context-differs").to_owned();
        notes.push((text, Tone::Warning));
    }
    if let Some((_, to)) = followed.blocked.iter().find(|(from, _)| *from == here) {
        let args = [("to", short_name(to).to_owned().into())];
        let text = crate::i18n::message("task-context-blocked", &args);
        notes.push((text, Tone::Warning));
    }
    for (from, _) in followed.blocked.iter().filter(|(_, to)| *to == here) {
        let args = [("from", short_name(from).to_owned().into())];
        let text = crate::i18n::message("task-context-blocked-here", &args);
        notes.push((text, Tone::Warning));
    }
    // This branch's own is reported as such.
    let unreadable = (followed.unreadable).saturating_sub(usize::from(read.saved.is_err()));
    if unreadable > 0 {
        let args = [("count", unreadable.into())];
        let text = crate::i18n::message("task-context-unreadable", &args);
        notes.push((text, Tone::Warning));
    }
    notes
}

/// The contexts whose branch is gone, folded in until asked for; nothing when there are none.
pub(super) fn show(ui: &mut Ui, window: &Window, acts: &mut Vec<Action>) {
    let leftovers = window.followed().map_or(&[][..], |f| &f.leftovers);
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
        ui.monospace(short_name(&saved.refname))
            .on_hover_text(whole(saved));
        let when = crate::git::relative_time(saved.saved, super::now());
        ui.label(RichText::new(when).color(t.text_faint));
        let adopt = egui::Button::new(crate::i18n::text("task-context-adopt")).small();
        let mut adopt = (ui.add_enabled(window.adopts(), adopt))
            .on_hover_text(crate::i18n::text("task-context-adopt-tip"));
        if window.pending.is_none() {
            adopt = adopt.on_disabled_hover_text(crate::i18n::text("task-context-adopt-occupied"));
        }
        if adopt.clicked() {
            acts.push(Action::TaskContext(TaskAct::Adopt(saved.refname.clone())));
        }
        let remove = egui::Button::new(crate::i18n::text("task-context-remove")).small();
        let remove = (ui.add_enabled(window.pending.is_none(), remove)).on_hover_text(whole(saved));
        if remove.clicked() {
            acts.push(Action::TaskContext(TaskAct::Discard(saved.refname.clone())));
        }
    });
    let blocked = window.followed().map_or(&[][..], |f| &f.blocked);
    if let Some((_, to)) = blocked.iter().find(|(from, _)| *from == saved.refname) {
        let args = [("to", short_name(to).to_owned().into())];
        let text = crate::i18n::message("task-context-leftover-blocked", &args);
        ui.add(egui::Label::new(RichText::new(text).color(t.warning)).wrap());
    }
    // Something to know it by, whichever field that is in.
    let whole = whole(saved);
    if let Some(line) = whole.lines().find(|line| !line.trim().is_empty()) {
        ui.add(egui::Label::new(RichText::new(line).color(t.text_dim)).truncate())
            .on_hover_text(&whole);
    }
}

/// Everything a context holds, to see before it is removed or replaced.
pub(super) fn whole(saved: &Saved) -> String {
    let task = &saved.task;
    let ranges: Vec<String> = task.ranges.iter().map(super::ranges::Range::line).collect();
    (std::iter::once(&task.next_step))
        .chain(&task.commands)
        .chain(&task.pins)
        .chain(&ranges)
        .chain(std::iter::once(&task.issue))
        .filter(|line| !line.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}
