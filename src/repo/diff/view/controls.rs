use super::*;
use crate::repo::diff::DiffAct;

/// The revisions of a commit's diff (or a comparison of two) its lines can link to: the file
/// after the change, and before it. `None` for changes not committed, which no forge has.
pub(in crate::repo::diff) fn sides(key: &DiffKey) -> Option<(String, String)> {
    match key {
        DiffKey::Commit { hash, .. } => Some((hash.clone(), format!("{hash}^"))),
        DiffKey::Range {
            from, to: Some(to), ..
        } => Some((to.clone(), from.clone())),
        DiffKey::Remerge { .. } | DiffKey::Range { to: None, .. } | DiffKey::Work(_) => None,
    }
}

/// "Lines 4–9" (and the others, when the lines moved apart): those the diff is limited to.
pub(super) fn lines_chip(ranges: &[crate::git::LineRange]) -> String {
    let parts: Vec<String> = ranges
        .iter()
        .map(|&(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a}–{b}")
            }
        })
        .collect();
    crate::i18n::message(
        if ranges.len() == 1 && ranges[0].0 == ranges[0].1 {
            "repo-core-line-range-one"
        } else {
            "repo-core-line-range-many"
        },
        &[("range", parts.join(", ").into())],
    )
}

pub(super) fn wrap_control(ui: &mut Ui, acts: &mut Vec<Action>) {
    let wrap = crate::settings::Settings::get(ui.ctx()).diff_wrap;
    if steady_toggle(ui, wrap, crate::i18n::text("repo-core-1785"))
        .on_hover_text(crate::i18n::text("repo-core-2387"))
        .clicked()
    {
        acts.push(Action::Diff(DiffAct::Wrap(!wrap)));
    }
}

/// Syntax: a reading mode, separate from staging and the patch's presentation options.
pub(super) fn syntax_control(ui: &mut Ui, on: bool, acts: &mut Vec<Action>) {
    if steady_toggle(ui, on, crate::i18n::text("repo-core-4046"))
        .on_hover_text(crate::i18n::text("repo-core-4047"))
        .clicked()
    {
        acts.push(Action::Diff(DiffAct::Structural(!on)));
    }
}

/// A selectable label as wide off as on (the selection outline adds its width on both sides),
/// so turning it on moves nothing after it.
fn steady_toggle(ui: &mut Ui, on: bool, text: &str) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
        .size()
        .x;
    let edge = ui.spacing().button_padding.x + ui.visuals().selection.stroke.width;
    ui.add(egui::Button::selectable(on, text).min_size(egui::vec2(text_w + 2.0 * edge, 0.0)))
}

/// Whitespace, whole file, side by side and unified toggles, laid out right to left.
pub(super) fn view_options(
    ui: &mut Ui,
    t: &Tokens,
    (split, ignore_ws, whole_file): (bool, bool, bool),
    acts: &mut Vec<Action>,
) {
    let ws = icons::small_button(
        ui,
        "pilcrow",
        if ignore_ws {
            crate::i18n::text("repo-core-2389")
        } else {
            crate::i18n::text("repo-core-2390")
        },
    );
    if ignore_ws {
        widgets::active_underline(ui, ws.rect, t.accent);
    }
    if ws.clicked() {
        acts.push(Action::Diff(DiffAct::Options {
            split,
            ignore_ws: !ignore_ws,
            whole_file,
        }));
    }
    let whole = icons::small_button(
        ui,
        "unfold-vertical",
        if whole_file {
            crate::i18n::text("repo-core-2392")
        } else {
            crate::i18n::text("repo-core-2393")
        },
    );
    if whole_file {
        widgets::active_underline(ui, whole.rect, t.accent);
    }
    if whole.clicked() {
        acts.push(Action::Diff(DiffAct::Options {
            split,
            ignore_ws,
            whole_file: !whole_file,
        }));
    }
    let s = icons::small_button(ui, "columns-2", crate::i18n::text("repo-core-2395"));
    if split {
        widgets::active_underline(ui, s.rect, t.accent);
    }
    if s.clicked() {
        acts.push(Action::Diff(DiffAct::Options {
            split: true,
            ignore_ws,
            whole_file,
        }));
    }
    let u = icons::small_button(ui, "rows-2", crate::i18n::text("repo-core-2397"));
    if !split {
        widgets::active_underline(ui, u.rect, t.accent);
    }
    if u.clicked() {
        acts.push(Action::Diff(DiffAct::Options {
            split: false,
            ignore_ws,
            whole_file,
        }));
    }
}

/// The previous and next change buttons, laid out right to left.
pub(super) fn change_steps(ui: &mut Ui, acts: &mut Vec<Action>) {
    if icons::small_button(
        ui,
        "arrow-down",
        &crate::i18n::message(
            "repo-core-2399",
            &[
                (
                    "NextChange",
                    crate::keymap::label(ui.ctx(), crate::keymap::Command::NextChange)
                        .to_string()
                        .into(),
                ),
                (
                    "NextChangeAlt",
                    crate::keymap::label(ui.ctx(), crate::keymap::Command::NextChangeAlt)
                        .to_string()
                        .into(),
                ),
            ],
        ),
    )
    .clicked()
    {
        acts.push(Action::Diff(DiffAct::Step(1)));
    }
    if icons::small_button(
        ui,
        "arrow-up",
        &crate::i18n::message(
            "repo-core-2401",
            &[
                (
                    "PreviousChange",
                    crate::keymap::label(ui.ctx(), crate::keymap::Command::PreviousChange)
                        .to_string()
                        .into(),
                ),
                (
                    "PreviousChangeAlt",
                    crate::keymap::label(ui.ctx(), crate::keymap::Command::PreviousChangeAlt)
                        .to_string()
                        .into(),
                ),
            ],
        ),
    )
    .clicked()
    {
        acts.push(Action::Diff(DiffAct::Step(-1)));
    }
}
