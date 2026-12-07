//! A field that searches branches as it is typed in, with the matches under it to pick from
//! by click, or by ↑ / ↓ and Enter.

use egui::{Key, Modifiers, RichText, Ui};

use crate::theme::Tokens;

use super::field;
use super::worktree_branch::{Choice, matches};

/// What happened in the field this frame.
pub(super) struct Picked {
    /// Another branch was typed or picked.
    pub(super) changed: bool,
    /// Enter picked a match, so it doesn't add the worktree too.
    pub(super) took_enter: bool,
}

/// The branch typed or picked in `text`, out of `choices`. `enter`: Enter was pressed.
pub(super) fn branch_search(
    ui: &mut Ui,
    text: &mut String,
    choices: &[Choice],
    enter: bool,
    focus: &mut bool,
) -> Picked {
    let t = Tokens::get(ui.ctx());
    let id = ui.make_persistent_id("worktree-branch-search");
    // Whether the list is open, and the match ↑ / ↓ is on. Typing, ↑ / ↓ or a click on the
    // field opens it; only picking closes it: never focus, or the fields under it would move
    // away from a click that takes the focus.
    let (mut open, mut cursor): (bool, usize) = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let edit = field(ui, text, crate::i18n::text("worktree-branch-search"), focus);
    let mut changed = edit.changed();
    let found = matches(choices, text);
    let at_text = found.iter().position(|c| c.name == text.trim());
    let exact = at_text.is_some();
    // Closed, or just typed in: on the branch typed, if it is one.
    if changed || !open {
        cursor = at_text.unwrap_or(0);
    }
    open |= changed || edit.clicked();
    let mut moved = false;
    if edit.has_focus() && !found.is_empty() {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            cursor = (cursor + 1).min(found.len() - 1);
            (open, moved) = (true, true);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            cursor = cursor.saturating_sub(1);
            (open, moved) = (true, true);
        }
    }
    cursor = cursor.min(found.len().saturating_sub(1));
    let shown = open || text.trim().is_empty();
    // Enter on the branch typed adds the worktree; on another match (of a part typed, or moved
    // to with ↑ / ↓), picks that one.
    let mut took_enter = false;
    if enter
        && (open || text.trim().is_empty())
        && let Some(c) = found.get(cursor)
        && c.name != text.trim()
    {
        *text = c.name.to_owned();
        (changed, took_enter, open) = (true, true, false);
    }
    if shown && !took_enter {
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, t.field_border))
            .corner_radius(t.radius)
            .inner_margin(egui::Margin::same(4))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (n, c) in found.iter().enumerate() {
                            // What Enter picks (closed, on a part typed: nothing).
                            let on = n == cursor && (open || exact || text.trim().is_empty());
                            let row = ui.horizontal(|ui| {
                                let pick = ui.selectable_label(on, c.name);
                                if c.remote {
                                    ui.label(
                                        RichText::new(crate::i18n::text("worktree-branch-remote"))
                                            .color(t.text_faint)
                                            .small(),
                                    );
                                }
                                pick
                            });
                            if on && moved {
                                row.response.scroll_to_me(None);
                            }
                            if row.inner.clicked() {
                                *text = c.name.to_owned();
                                (changed, open) = (true, false);
                            }
                        }
                        if found.is_empty() {
                            let why = if choices.is_empty() {
                                crate::i18n::text("repo-core-1552")
                            } else {
                                crate::i18n::text("worktree-branch-no-match")
                            };
                            ui.label(RichText::new(why).color(t.text_faint));
                        }
                    });
            });
    }
    ui.data_mut(|d| d.insert_temp(id, (open, cursor)));
    Picked {
        changed,
        took_enter,
    }
}
