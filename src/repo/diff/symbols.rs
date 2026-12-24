//! Following the name right-clicked in a diff, at the commit of the side it is on (see
//! `symbol_biography::navigate`).
use super::DiffData;
use super::link::link_lines;
use super::select::Hit;
use crate::repo::symbol_biography::navigate::{Place, items as entries, name_at};
use crate::repo::{Action, DiffKey};
use egui::{Id, Ui};

/// Where the last right-click on the lines of a diff was: which diff, and the character.
fn clicked_id() -> Id {
    Id::new("diff_symbol_click")
}

fn diff_id(key: &DiffKey) -> Id {
    Id::new(("diff_symbols", format!("{key:?}")))
}

pub(super) fn note_right_click(ui: &Ui, key: &DiffKey, hits: &[(Hit, bool)]) {
    let hit = hits.iter().find(|(_, over)| *over).map(|(hit, _)| *hit);
    ui.data_mut(|d| d.insert_temp(clicked_id(), (diff_id(key), hit)));
}

/// The menu's entries for the name right-clicked in the diff of `key`.
pub(super) fn items(ui: &mut Ui, key: &DiffKey, data: &DiffData, acts: &mut Vec<Action>) {
    let clicked = ui
        .data(|d| d.get_temp::<(Id, Option<Hit>)>(clicked_id()))
        .filter(|(diff, _)| *diff == diff_id(key))
        .and_then(|(_, hit)| hit);
    let line = clicked
        .and_then(|(row, side, _)| link_lines(&data.lines, (row, row), side))
        .map(|(old, lines)| (old, lines.first as usize));
    let old = line.is_some_and(|(old, _)| old);
    // Each side's revision and path; a renamed file has its old name before the change.
    let path = key.path();
    let revs = super::view::sides(key);
    let new = revs.as_ref().map(|(new, _)| (new.as_str(), path));
    let before = super::images::renamed_from(&data.header).unwrap_or(path);
    let before = revs.as_ref().map(|(_, old)| (old.as_str(), before));
    let (here, other) = if old { (before, new) } else { (new, before) };
    let place = Place {
        rev: here.map(|(rev, _)| rev),
        path: here.map_or(path, |(_, path)| path),
        other,
        old,
    };
    let picked = clicked.zip(line).and_then(|((row, _, column), (_, line))| {
        let (name, nth) = name_at(place.path, &data.lines.get(row)?.text, column)?;
        Some((line, name, nth))
    });
    entries(ui, &place, picked, acts);
}
