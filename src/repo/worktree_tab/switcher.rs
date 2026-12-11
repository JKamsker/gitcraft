//! The tab strip's chip for a linked worktree, the switcher it opens, and how a worktree with
//! uncommitted changes is marked.

use std::path::PathBuf;
use std::sync::Arc;

use egui::{Align2, Galley, Rect, Response, Sense, Ui, pos2, vec2};

use super::{TabLabel, fit_branch, picker_entries};
use crate::git::Worktree;
use crate::icons;
use crate::repo::RepoTab;
use crate::theme::{self, Tokens};

pub(crate) const SWITCHER_W: f32 = 340.0;
const SWITCHER_ROW_H: f32 = 26.0;
const SWITCHER_LIST_H: f32 = 340.0;

/// The chip after a tab's name while it is on a linked worktree: the branch, then the button
/// that closes the worktree.
#[derive(Clone)]
pub(crate) struct Chip {
    branch: Arc<Galley>,
    pub full_name: String,
    pub width: f32,
}

/// Width of the end of the chip with the button that closes the worktree.
pub(crate) const CHIP_CLOSE_W: f32 = 20.0;

/// The chip for `label`, if it has one: the main worktree has none. It is at most `max_w` wide,
/// however wide the branch's characters are.
pub(crate) fn chip_for(ui: &Ui, label: &TabLabel, max_w: f32) -> Option<Chip> {
    let name = label.branch.as_deref()?;
    let t = Tokens::get(ui.ctx());
    let layout = |text: String| {
        ui.painter()
            .layout_no_wrap(text, egui::FontId::proportional(11.5), t.text_dim)
    };
    let short = fit_branch(name, max_w - 22.0 - CHIP_CLOSE_W, |text| {
        layout(text.to_owned()).size().x
    });
    let branch = layout(short);
    let width = branch.size().x + 22.0 + CHIP_CLOSE_W;
    Some(Chip {
        branch,
        full_name: name.to_owned(),
        width,
    })
}

/// Draws the chip at `rect`. Only the active tab's chip reacts: `hovered` is about that.
pub(crate) fn paint_chip(ui: &Ui, rect: Rect, chip: &Chip, active: bool, hovered: bool) {
    let t = Tokens::get(ui.ctx());
    let fill = if hovered {
        t.pressed
    } else if active {
        t.field
    } else {
        t.hover.gamma_multiply(0.5)
    };
    ui.painter().rect_filled(rect, t.radius_sm, fill);
    let y = rect.center().y;
    icons::paint(
        ui,
        Rect::from_center_size(pos2(rect.left() + 12.0, y), vec2(12.0, 12.0)),
        "git-branch",
        11.0,
        t.text_faint,
    );
    ui.painter().galley(
        pos2(rect.left() + 21.0, y - chip.branch.size().y / 2.0),
        chip.branch.clone(),
        t.text_dim,
    );
}

/// What was picked in the switcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The worktree at this folder, to switch to.
    Worktree(PathBuf),
    /// The task context of the branch checked out.
    TaskContext,
}

/// The switcher's contents: a search field, the worktrees and the task context of the branch
/// checked out. Returns what was picked.
pub(crate) fn switcher(
    ui: &mut Ui,
    tab: &RepoTab,
    query: &mut String,
    wants_focus: &mut bool,
) -> Option<Pick> {
    let t = Tokens::get(ui.ctx());
    let mut picked = None;
    let field = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(crate::i18n::text("repo-core-3780"))
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(8, 4)),
            )
        })
        .inner;
    if *wants_focus {
        field.request_focus();
        *wants_focus = false;
    }
    let background = tab.background_work();
    let entries = picker_entries(&tab.worktrees, background, query);
    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        picked = (entries.iter())
            .find(|w| !w.current)
            .map(|w| Pick::Worktree(w.path.clone()));
    }
    if entries.is_empty() {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 8))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::text("repo-core-3781")).color(t.text_dim),
                );
            });
        return picked.or_else(|| task_row(ui, tab));
    }
    egui::ScrollArea::vertical()
        .id_salt("worktree-switcher")
        .max_height(SWITCHER_LIST_H)
        .auto_shrink([false, true])
        .show_rows(ui, SWITCHER_ROW_H, entries.len(), |ui, rows| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for wt in &entries[rows] {
                let work = background
                    .iter()
                    .find(|(path, _)| *path == wt.path)
                    .map(|(_, work)| *work);
                let next = wt.branch.as_deref().and_then(|b| tab.task_next_step(b));
                if switcher_row(ui, wt, work, next).clicked() && !wt.current {
                    picked = Some(Pick::Worktree(wt.path.clone()));
                }
            }
        });
    picked.or_else(|| task_row(ui, tab))
}

/// The row that opens the task context of the branch checked out, when there is one.
fn task_row(ui: &mut Ui, tab: &RepoTab) -> Option<Pick> {
    if !tab.task_context_offered() {
        return None;
    }
    ui.separator();
    let t = Tokens::get(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), SWITCHER_ROW_H), Sense::click());
    let label = crate::i18n::text("task-context-switcher");
    crate::repo::widgets::a11y(&resp, egui::WidgetType::Button, label);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, t.hover);
    }
    let y = rect.center().y;
    icons::paint(
        ui,
        Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(14.0, 14.0)),
        "book-open",
        13.0,
        t.text_faint,
    );
    ui.painter().text(
        pos2(rect.left() + 32.0, y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        t.text,
    );
    let resp = resp.on_hover_text(crate::i18n::text("task-context-switcher-tip"));
    resp.clicked().then_some(Pick::TaskContext)
}

/// How many files with uncommitted changes `wt` has, when it has any and isn't the worktree shown,
/// whose changes are in the list on the right already.
pub(in crate::repo) fn changes_elsewhere(wt: &Worktree) -> Option<usize> {
    wt.changes.filter(|&n| n > 0 && !wt.current)
}

/// The dot that stands for a worktree's uncommitted changes, in place of its icon.
pub(in crate::repo) fn paint_dirty(painter: &egui::Painter, t: &Tokens, center: egui::Pos2) {
    painter.circle_filled(center, 4.0, t.warning);
}

/// What the hover text of a worktree says about its uncommitted changes, if it has any.
pub(in crate::repo) fn changes_line(wt: &Worktree) -> Option<String> {
    match changes_elsewhere(wt)? {
        1 => Some(crate::i18n::text("repo-core-3783").to_owned()),
        n => Some(crate::i18n::message("repo-core-3784", &[("n", (n).into())])),
    }
}

fn switcher_row(ui: &mut Ui, wt: &Worktree, work: Option<&str>, next: Option<&str>) -> Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), SWITCHER_ROW_H), Sense::click());
    crate::repo::widgets::a11y_selected(
        &resp,
        || {
            let changes = changes_line(wt).unwrap_or_default();
            let path = crate::remote::display(&wt.path);
            let notes = [(wt.current, crate::i18n::text("repo-core-3567"))];
            let base = crate::a11y::labels::worktree(&path, wt.branch.as_deref(), None, &notes);
            crate::a11y::labels::join([base.as_str(), work.unwrap_or(""), changes.as_str()])
        },
        wt.current,
    );
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, t.hover);
    }
    let y = rect.center().y;
    if wt.current {
        icons::paint(
            ui,
            Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(14.0, 14.0)),
            "check",
            13.0,
            t.accent,
        );
    } else if changes_elsewhere(wt).is_some() {
        paint_dirty(ui.painter(), &t, pos2(rect.left() + 18.0, y));
    }
    let mut right = rect.right() - 10.0;
    let tag = work.or(wt.main.then_some("main"));
    if let Some(tag) = tag {
        let color = if work.is_some() {
            t.accent_fg
        } else {
            t.text_faint
        };
        let text = ui.painter().text(
            pos2(right, y),
            Align2::RIGHT_CENTER,
            tag,
            theme::medium(11.0),
            color,
        );
        right = text.left() - 8.0;
        if work.is_some() {
            ui.painter()
                .circle_filled(pos2(right + 2.0, y), 3.0, t.accent);
            right -= 6.0;
        }
    }
    if next.is_some() {
        let at = Rect::from_center_size(pos2(right - 7.0, y), vec2(12.0, 12.0));
        icons::paint(ui, at, "book-open", 11.0, t.text_faint);
        right -= 18.0;
    }
    let name = wt
        .branch
        .clone()
        .unwrap_or_else(|| format!("{} ({})", wt.name(), wt.head.get(..7).unwrap_or(&wt.head)));
    let font = if wt.current {
        theme::semibold(12.5)
    } else {
        egui::FontId::proportional(12.5)
    };
    ui.painter().with_clip_rect(rect.with_max_x(right)).text(
        pos2(rect.left() + 32.0, y),
        Align2::LEFT_CENTER,
        name,
        font,
        t.text,
    );
    let mut tip = wt.path.display().to_string();
    if let Some(line) = changes_line(wt) {
        tip.push_str(&format!("\n{line}"));
    }
    if let Some(next) = next {
        let line = if next.is_empty() {
            crate::i18n::text("task-context-switcher-saved").to_owned()
        } else {
            crate::i18n::message(
                "task-context-menu-next",
                &[("step", next.to_owned().into())],
            )
        };
        tip.push_str(&format!("\n{line}"));
    }
    resp.on_hover_text(tip)
}
