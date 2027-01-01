//! How the patch of a commit changed between two versions of a series (the diff of the two
//! diffs range-diff prints), drawn the way a diff is: removed and added lines on their colours,
//! the changed part of a line paired with its counterpart marked.

use egui::{Rect, Sense, Ui, vec2};

use super::load::highlight_sides;
use super::paint::paint_line;
use super::parse::{pair_lines, parse};
use super::rows::{gutter_mark, line_label, map_keyboard};
use super::select::Side;
use super::{DiffData, DiffLine, Kind, LINE_H, MARK_W, NUM_W};
use crate::repo::highlight::{MAX_LINE_CHARS, Spans, cap_line};
use crate::repo::pr_review::{DiffReview, LineTarget, unified_spot};
use crate::theme::{self, Tokens};

/// The lines of a diff of patches (each starting with its outer mark: ` `, `-`, `+` or `@`,
/// then the patch's own line) made ready to draw.
pub(in crate::repo) fn interdiff_data(body: &[String]) -> DiffData {
    let lines: Vec<DiffLine> = body.iter().map(|raw| interdiff_line(raw)).collect();
    let spans = vec![None; lines.len()];
    drawable(lines, spans)
}

/// The patch of the file at `path` as a forge gives it, from its first hunk on, made ready to
/// draw. It is all there is to it: neither the file nor a repository is at hand.
pub(in crate::repo) fn forge_patch(path: &str, patch: &str, dark: bool) -> DiffData {
    let lines = parse(patch);
    let spans = highlight_sides(path, &lines, dark);
    drawable(lines, spans)
}

fn drawable(mut lines: Vec<DiffLine>, mut spans: Vec<Option<Spans>>) -> DiffData {
    let (mut changed, split) = pair_lines(&lines);
    let mut uncut = std::collections::HashMap::new();
    for (i, (line, spans)) in lines.iter_mut().zip(&mut spans).enumerate() {
        if let Some(whole) = cap_line(&mut line.text, spans.as_mut()) {
            uncut.insert(i, whole);
        }
    }
    for range in changed.iter_mut().flatten() {
        *range = (range.0.min(MAX_LINE_CHARS), range.1.min(MAX_LINE_CHARS));
    }
    let longest = lines
        .iter()
        .map(|l| l.text.chars().count())
        .max()
        .unwrap_or(0);
    DiffData {
        spans,
        lines,
        changed,
        split,
        image: None,
        lfs: None,
        header: String::new(),
        partial: false,
        new_file: false,
        longest,
        uncut,
        map: Default::default(),
        ..Default::default()
    }
}

/// One line: the outer mark says whether the patch lost it, gained it or kept it; `@` marks
/// where a part of the patch starts, as does range-diff's `## file ##` heading of a file.
fn interdiff_line(raw: &str) -> DiffLine {
    let mut chars = raw.chars();
    let mark = chars.next().unwrap_or(' ');
    let rest = chars.as_str();
    let kind = match mark {
        '+' => Kind::Add,
        '-' => Kind::Del,
        '@' => Kind::Hunk,
        _ if rest.trim_start().starts_with("## ") => Kind::Hunk,
        _ => Kind::Context,
    };
    let text = if kind == Kind::Hunk && mark == '@' {
        raw.to_owned()
    } else {
        rest.to_owned()
    };
    DiffLine {
        kind,
        old: None,
        new: None,
        text: text.replace('\t', "    "),
        raw: raw.to_owned(),
    }
}

/// Draws `data`'s lines, scrolling both ways, in what is left of `ui`.
pub(in crate::repo) fn interdiff_rows(
    ui: &mut Ui,
    data: &DiffData,
    id: impl std::hash::Hash + std::fmt::Debug,
) {
    rows(ui, data, ("interdiff", id), Side::Both, None, None);
}

/// Draws a [`forge_patch`] with its line numbers. `line`: the one to scroll to, as an index.
/// With `review`, the lines take comments: gives back the one that was clicked for that.
pub(in crate::repo) fn forge_patch_rows(
    ui: &mut Ui,
    data: &DiffData,
    id: impl std::hash::Hash + std::fmt::Debug,
    line: Option<usize>,
    review: Option<&DiffReview>,
) -> Option<LineTarget> {
    rows(ui, data, ("forge-patch", id), Side::Unified, line, review)
}

fn rows(
    ui: &mut Ui,
    data: &DiffData,
    id: impl std::hash::Hash + std::fmt::Debug,
    side: Side,
    line: Option<usize>,
    review: Option<&DiffReview>,
) -> Option<LineTarget> {
    let mut picked = None;
    let t = Tokens::get(ui.ctx());
    let font = theme::mono(12.0);
    let char_w = ui
        .painter()
        .layout_no_wrap("M".to_owned(), font.clone(), t.text)
        .size()
        .x;
    ui.spacing_mut().item_spacing.y = 0.0;
    let gutter = if side == Side::Both {
        24.0
    } else {
        NUM_W * 2.0 + MARK_W
    };
    // One stop for the keyboard, whose arrows scroll the lines.
    let body = ui.available_rect_before_wrap();
    let keys = ui.interact(
        body,
        ui.id().with(("patch-lines", &id)),
        Sense::focusable_noninteractive(),
    );
    crate::a11y::pane(&keys, || crate::i18n::text("clone-free-changes").to_owned());
    let mut scroll = egui::ScrollArea::both().id_salt(id).auto_shrink(false);
    if let Some(line) = line {
        scroll = scroll.vertical_scroll_offset(line.saturating_sub(3) as f32 * LINE_H);
    }
    if keys.has_focus() {
        let arrows = egui::EventFilter {
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(keys.id, arrows));
        let at = ui.data(|d| d.get_temp::<f32>(keys.id)).unwrap_or(0.0);
        let total = data.lines.len() as f32 * LINE_H;
        if let Some(at) = map_keyboard(ui, at, body.height(), total) {
            scroll = scroll.vertical_scroll_offset(at);
        }
    }
    let shown = scroll.show_rows(ui, LINE_H, data.lines.len(), |ui, range| {
        let width = (gutter + data.longest as f32 * char_w + 24.0).max(ui.available_width());
        for i in range {
            let (rect, row) = ui.allocate_exact_size(vec2(width, LINE_H), Sense::hover());
            crate::a11y::a11y(&row, egui::WidgetType::Label, || line_label(&data.lines[i]));
            paint_line(
                ui, rect, data, i, side, 0.0, &font, &t, false, None, None, None,
            );
            let line = &data.lines[i];
            if let Some(review) = review
                && let Some(spot) = unified_spot(line.kind, line.old, line.new, &review.marks)
            {
                let area = Rect::from_min_size(rect.min, vec2(NUM_W * 2.0, LINE_H));
                let id = ui.id().with(("patch-gutter", i));
                let gutter = ui.interact(area, id, Sense::click());
                let tip = crate::i18n::text("repo-core-2314");
                picked = gutter_mark(ui, &gutter, review, spot, tip).or(picked.take());
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(keys.id, shown.state.offset.y));
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| (*l).to_owned()).collect()
    }

    #[test]
    fn outer_marks_decide_how_a_line_shows() {
        let data = interdiff_data(&body(&[
            "@@ Metadata",
            "  ## Commit message ##",
            "-    change ten",
            "+    change ten (again)",
            " @@ big.txt",
            "  9",
            "-+ten",
            "++TEN",
            "",
        ]));
        let kinds: Vec<Kind> = data.lines.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Hunk,
                Kind::Hunk,
                Kind::Del,
                Kind::Add,
                Kind::Context,
                Kind::Context,
                Kind::Del,
                Kind::Add,
                Kind::Context,
            ]
        );
        // The patch's own marks stay in the text; the outer one is the colour.
        assert_eq!(data.lines[6].text, "+ten");
        assert_eq!(data.lines[7].text, "+TEN");
        assert_eq!(data.lines[0].text, "@@ Metadata");
        // A removed line and the added one after it have their changed part marked.
        assert!(data.changed[2].is_some() && data.changed[3].is_some());
        assert_eq!(data.longest, "    change ten (again)".len());
    }

    #[test]
    fn a_patch_from_a_forge_keeps_its_line_numbers() {
        let data = forge_patch(
            "a.rs",
            "@@ -1,2 +1,2 @@\n fn a() {}\n-let old = 1;\n+let new = 1;",
            true,
        );
        let numbers: Vec<_> = data.lines.iter().map(|l| (l.kind, l.old, l.new)).collect();
        assert_eq!(
            numbers,
            [
                (Kind::Hunk, None, None),
                (Kind::Context, Some(1), Some(1)),
                (Kind::Del, Some(2), None),
                (Kind::Add, None, Some(2)),
            ]
        );
        assert!(data.spans[1].is_some() && data.changed[2].is_some());
    }

    #[test]
    fn tabs_and_very_long_lines_are_drawable() {
        let long = format!("+{}", "é".repeat(MAX_LINE_CHARS + 50));
        let data = interdiff_data(&body(&["+\tx", &long]));
        assert_eq!(data.lines[0].text, "    x");
        assert!(data.lines[1].text.ends_with("more characters"));
        assert!(data.uncut.contains_key(&1));
    }
}
