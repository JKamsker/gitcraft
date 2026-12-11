//! What the pages' controls share: their widths, so they line up, a note under a checkbox, and
//! reading the numbers typed into them.

use egui::Ui;

use super::layout;

/// Width of the drop-down lists, so they line up.
pub(super) const COMBO_WIDTH: f32 = 230.0;
/// Width of the text fields.
pub(super) const FIELD_WIDTH: f32 = 300.0;
/// Width of the sliders' track.
pub(super) const SLIDER_WIDTH: f32 = 240.0;

/// A note under a checkbox, lined up with the checkbox's text.
pub(super) fn indented_note(ui: &mut Ui, text: impl Into<String>) {
    let s = ui.spacing();
    let indent = s.icon_width + s.icon_spacing;
    // Close under the checkbox, whose row is taller than its text.
    ui.add_space(-6.0);
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: indent as i8,
            ..Default::default()
        })
        .show(ui, |ui| layout::note(ui, text));
}

/// Parse the editable numbers we format for the selected locale. Without the matching
/// parser, egui would read German "2.000" as two rather than two thousand.
pub(super) fn parse_localized_number(input: &str) -> Option<f64> {
    let (group, decimal) = match crate::i18n::language() {
        crate::i18n::Language::English => (',', '.'),
        crate::i18n::Language::German => ('.', ','),
    };
    let input = input.trim();
    let mut parts = input.split(decimal);
    let integer = parts.next()?;
    let fraction = parts.next();
    if parts.next().is_some() || fraction.is_some_and(|s| s.contains(group)) {
        return None;
    }
    let unsigned = integer.strip_prefix(['-', '+']).unwrap_or(integer);
    let groups: Vec<_> = unsigned.split(group).collect();
    if groups.len() > 1
        && (groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|s| s.len() != 3))
    {
        return None;
    }
    let value = input
        .replace(group, "")
        .replace(decimal, ".")
        .parse::<f64>()
        .ok()?;
    value.is_finite().then_some(value)
}
