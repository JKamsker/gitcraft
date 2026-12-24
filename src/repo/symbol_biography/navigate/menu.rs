//! "Go to definition" and "Find references" in the right-click menu of lines of code.
use super::{SymbolAct, Tab};
use crate::git::investigations::symbols::navigate::{Ask, LANGUAGES, supported, word_at};
use crate::menu_item::MenuItem;
use crate::repo::Action;
use egui::Ui;

/// The character last right-clicked, in the text of its line.
#[derive(Clone)]
struct Pointed {
    line: usize,
    column: usize,
    text: String,
}

fn id() -> egui::Id {
    egui::Id::new("symbol-navigation-pointed")
}

/// Notes the character right-clicked: `column` of `text`, the line `line` (from 1) of a file.
pub(in crate::repo) fn point(ui: &Ui, line: usize, column: usize, text: &str) {
    let pointed = Pointed {
        line,
        column,
        text: text.to_owned(),
    };
    ui.data_mut(|d| d.insert_temp(id(), pointed));
}

/// The name at `column` of `text`, a line of the file `path`, and which of its occurrences on
/// the line that is. A click past the middle of a character counts as after it.
pub(in crate::repo) fn name_at(path: &str, text: &str, column: usize) -> Option<(String, usize)> {
    word_at(path, text, column).or_else(|| word_at(path, text, column.checked_sub(1)?))
}

/// The name right-clicked in the file `path`, when that was on one of the `lines` shown: its
/// line, the name and which of its occurrences there.
pub(in crate::repo) fn pointed(
    ui: &Ui,
    lines: std::ops::RangeInclusive<usize>,
    path: &str,
) -> Option<Picked> {
    let at = ui
        .data(|d| d.get_temp::<Pointed>(id()))
        .filter(|p| lines.contains(&p.line))?;
    let (name, nth) = name_at(path, &at.text, at.column)?;
    Some((at.line, name, nth))
}

/// The line (from 1) a name was picked on, the name, and which of its occurrences there.
type Picked = (usize, String, usize);

/// The file at a revision that a menu is about.
pub(in crate::repo) struct Place<'a> {
    /// `None`: not in a commit, so there is no revision to read.
    pub rev: Option<&'a str>,
    pub path: &'a str,
    /// The other side of the diff: its revision, and the file's path there.
    pub other: Option<(&'a str, &'a str)>,
    /// `rev` is the diff's old side.
    pub old: bool,
}

/// The two entries, for the name `picked` at `place`; greyed out with why when it can't be
/// followed.
pub(in crate::repo) fn items(
    ui: &mut Ui,
    place: &Place<'_>,
    picked: Option<Picked>,
    acts: &mut Vec<Action>,
) {
    let unsupported;
    let refused = if !cfg!(feature = "symbol-history") {
        Some(crate::i18n::text("symbol-nav-disabled"))
    } else if !supported(place.path) {
        unsupported = crate::i18n::message(
            "symbol-nav-unsupported",
            &[
                ("path", place.path.to_owned().into()),
                ("languages", LANGUAGES.into()),
            ],
        );
        Some(unsupported.as_str())
    } else if place.rev.is_none() {
        Some(crate::i18n::text("symbol-nav-uncommitted"))
    } else if picked.is_none() {
        Some(crate::i18n::text("symbol-nav-no-word"))
    } else {
        None
    };
    let name = picked.as_ref().filter(|_| refused.is_none());
    for (tab, icon, plain, named) in [
        (
            Tab::Definitions,
            "code",
            "symbol-nav-definition",
            "symbol-nav-definition-of",
        ),
        (
            Tab::References,
            "search",
            "symbol-nav-references",
            "symbol-nav-references-of",
        ),
    ] {
        let label = match name {
            Some((_, name, _)) => crate::i18n::message(named, &[("name", name.clone().into())]),
            None => crate::i18n::text(plain).to_owned(),
        };
        let clicked = MenuItem::new(label)
            .icon(icon)
            .refused(refused)
            .explained_below(tab == Tab::Definitions)
            .show(ui)
            .clicked();
        if clicked && let (Some((line, name, nth)), Some(rev)) = (name, place.rev) {
            acts.push(Action::Symbols(SymbolAct::Find(
                Ask {
                    name: name.clone(),
                    rev: rev.to_owned(),
                    path: Some(place.path.to_owned()),
                    at: Some((*line, *nth)),
                    other: place
                        .other
                        .map(|(rev, path)| (rev.to_owned(), path.to_owned())),
                    old: place.old,
                },
                tab,
            )));
        }
    }
}
