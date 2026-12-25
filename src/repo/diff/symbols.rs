//! Following the name right-clicked in a diff, at the commit of the side it is on (see
//! `symbol_biography::navigate`).
use super::link::link_lines;
use super::select::Hit;
use super::{DiffData, old_name};
use crate::repo::symbol_biography::navigate::{Place, items as entries, name_at, note, noted};
use crate::repo::{Action, DiffKey};
use egui::Ui;

/// The character right-clicked in the lines of the diff of the key.
#[derive(Clone)]
struct Clicked(DiffKey, Option<Hit>);

pub(super) fn note_right_click(ui: &Ui, key: &DiffKey, hits: &[(Hit, bool)]) {
    let hit = hits.iter().find(|(_, over)| *over).map(|(hit, _)| *hit);
    note(ui, Clicked(key.clone(), hit));
}

/// The commits of a diff's two sides, new and old: `None` for one that is in no commit.
pub(super) fn revisions(key: &DiffKey) -> (Option<String>, Option<String>) {
    match key {
        DiffKey::Commit { hash, .. } => (Some(hash.clone()), Some(format!("{hash}^"))),
        DiffKey::Range { from, to, .. } => (to.clone(), Some(from.clone())),
        // Before it is git's own merge, which was never committed.
        DiffKey::Remerge { hash, .. } => (Some(hash.clone()), None),
        DiffKey::Work(_) => (None, None),
    }
}

/// The menu's entries for the name right-clicked in the diff of `key`.
pub(super) fn items(ui: &mut Ui, key: &DiffKey, data: &DiffData, acts: &mut Vec<Action>) {
    let clicked = noted::<Clicked>(ui)
        .filter(|Clicked(diff, _)| diff == key)
        .and_then(|Clicked(_, hit)| hit);
    let line = clicked
        .and_then(|(row, side, _)| link_lines(&data.lines, (row, row), side))
        .map(|(old, lines)| (old, lines.first as usize));
    let old = line.is_some_and(|(old, _)| old);
    // Each side's revision and path; a renamed file has its old name before the change.
    let path = key.path();
    let before = old_name(&data.header).unwrap_or_else(|| path.to_owned());
    let (new, base) = revisions(key);
    let new = (new, path);
    let base = (base, before.as_str());
    let (here, other) = if old { (&base, &new) } else { (&new, &base) };
    let place = Place {
        rev: here.0.as_deref(),
        path: here.1,
        other: other.0.as_deref().map(|rev| (rev, other.1)),
        old,
    };
    let picked = clicked.zip(line).and_then(|((row, _, column), (_, line))| {
        let (name, nth) = name_at(place.path, &data.lines.get(row)?.text, column)?;
        Some((line, name, nth))
    });
    entries(ui, &place, picked, acts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_without_a_commit_has_no_revision() {
        let path = || "a.rs".to_owned();
        let range = |to: Option<&str>| DiffKey::Range {
            from: "a".into(),
            to: to.map(Into::into),
            path: path(),
        };
        let sides =
            |new: Option<&str>, old: Option<&str>| (new.map(str::to_owned), old.map(str::to_owned));
        assert_eq!(revisions(&range(Some("b"))), sides(Some("b"), Some("a")));
        // Compared with the working tree: only the removed lines are in a commit.
        assert_eq!(revisions(&range(None)), sides(None, Some("a")));
        let merge = DiffKey::Remerge {
            hash: "m".into(),
            path: path(),
            old_path: None,
            conflicts: Vec::new(),
        };
        assert_eq!(revisions(&merge), sides(Some("m"), None));
    }
}
