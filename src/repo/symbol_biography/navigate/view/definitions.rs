//! The definitions found, and each one compared with the other revision's.
use super::super::Navigation;
use super::Wish;
use crate::git::investigations::dossier::Seed;
use crate::git::investigations::symbols::navigate::{
    Answer, Ask, Definition, Kind, Other, Pair, language,
};
use crate::i18n::{message, text};
use crate::repo::diff::line_diff::Edit;
use crate::repo::short;
use crate::theme::Tokens;
use egui::{RichText, Ui};

/// Longer lines are cut in the page; the file has them whole.
const MAX_LINE: usize = 2000;

fn kind(kind: Kind) -> &'static str {
    text(match kind {
        Kind::Function => "symbol-nav-kind-function",
        Kind::Declaration => "symbol-nav-kind-declaration",
        Kind::Type => "symbol-nav-kind-type",
        Kind::Alias => "symbol-nav-kind-alias",
        Kind::Constant => "symbol-nav-kind-constant",
        Kind::Variable => "symbol-nav-kind-variable",
        Kind::Field => "symbol-nav-kind-field",
        Kind::Member => "symbol-nav-kind-member",
        Kind::Module => "symbol-nav-kind-module",
        Kind::Macro => "symbol-nav-kind-macro",
        Kind::Local => "symbol-nav-kind-local",
    })
}

fn title(d: &Definition) -> String {
    format!("{} {} · {}:{}", kind(d.kind), d.qualified, d.path, d.line)
}

pub(super) fn definitions(ui: &mut Ui, page: &Navigation, answer: &Answer, wishes: &mut Vec<Wish>) {
    let chosen = page.chosen.min(answer.definitions.len().saturating_sub(1));
    let Some(definition) = answer.definitions.get(chosen) else {
        let ask = page.ask.as_ref();
        let language = ask.and_then(|ask| Some((ask, language(ask.path.as_deref()?)?)));
        ui.label(match &language {
            _ if answer.limits.partial() => text("symbol-nav-none-partial").to_owned(),
            Some((_, name)) => message("symbol-nav-none-in", &[("language", (*name).into())]),
            None => text("symbol-nav-none").to_owned(),
        });
        // A name typed may be another language's than the file the page was opened from.
        if let Some((ask, _)) = language
            && ui.button(text("symbol-nav-every-language")).clicked()
        {
            wishes.push(Wish::Find(Ask {
                path: None,
                at: None,
                ..ask.clone()
            }));
        }
        if let Some(other) = answer.other.as_ref().filter(|o| o.definitions > 0) {
            ui.label(message(
                "symbol-nav-none-but",
                &[
                    ("count", other.definitions.into()),
                    ("rev", short(&other.rev).to_owned().into()),
                ],
            ));
        }
        return;
    };
    if answer.definitions.len() > 1 {
        ui.label(text("symbol-nav-several"));
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .id_salt(("symbol-nav-definitions", page.searches))
            .max_height(height * 6.0)
            .show_rows(ui, height, answer.definitions.len(), |ui, range| {
                for i in range {
                    if ui
                        .selectable_label(i == chosen, title(&answer.definitions[i]))
                        .clicked()
                    {
                        wishes.push(Wish::Choose(i));
                    }
                }
            });
        ui.separator();
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong(title(definition));
        open(ui, &answer.rev, definition, wishes);
    });
    let mut changed = false;
    if let Some(other) = &answer.other
        && let Some(pair) = other.pairs.get(chosen)
    {
        changed = matches!(pair, Pair::Changed(_));
        counterpart(ui, page, other, pair, definition, wishes);
    }
    let old = page.ask.as_ref().is_some_and(|ask| ask.old);
    let id = ("symbol-nav-body", page.searches, chosen, page.whole);
    match page.changes.get(chosen).filter(|_| changed && !page.whole) {
        Some(change) => body(ui, id, change, definition.first, old),
        None => {
            let own: Vec<_> = definition.body.lines().map(|l| (Edit::Same, l)).collect();
            body(ui, id, &own, definition.first, old);
        }
    }
}

fn open(ui: &mut Ui, rev: &str, d: &Definition, wishes: &mut Vec<Wish>) {
    let at = short(rev).to_owned();
    if ui
        .button(message("symbol-nav-open", &[("rev", at.into())]))
        .clicked()
    {
        wishes.push(Wish::Open(Seed {
            commit: rev.to_owned(),
            path: d.path.clone(),
            line: d.line,
        }));
    }
}

/// Says what the definition is at the other revision.
fn counterpart(
    ui: &mut Ui,
    page: &Navigation,
    other: &Other,
    pair: &Pair,
    own: &Definition,
    wishes: &mut Vec<Wish>,
) {
    let rev = short(&other.rev).to_owned();
    ui.horizontal_wrapped(|ui| {
        let (id, theirs) = match pair {
            Pair::Same(d) => ("symbol-nav-same", Some(d)),
            Pair::Changed(d) => ("symbol-nav-changed", Some(d)),
            Pair::Missing if other.partial => ("symbol-nav-absent-partial", None),
            Pair::Missing => ("symbol-nav-absent", None),
            Pair::Ambiguous(_) => ("symbol-nav-ambiguous", None),
        };
        let count = match pair {
            Pair::Ambiguous(count) => *count,
            _ => 0,
        };
        ui.label(message(id, &[("rev", rev.into()), ("count", count.into())]));
        if let Some(theirs) = theirs {
            if theirs.path != own.path || theirs.qualified != own.qualified {
                ui.label(message(
                    "symbol-nav-was",
                    &[
                        ("name", theirs.qualified.clone().into()),
                        ("path", theirs.path.clone().into()),
                    ],
                ));
            }
            open(ui, &other.rev, theirs, wishes);
            if other.partial {
                ui.weak(text("symbol-nav-other-partial"));
            }
        }
        if matches!(pair, Pair::Changed(_)) {
            for (whole, label) in [(false, "symbol-nav-changes"), (true, "symbol-nav-text")] {
                if ui
                    .selectable_label(page.whole == whole, text(label))
                    .clicked()
                {
                    wishes.push(Wish::Whole(whole));
                }
            }
        }
    });
}

/// Lines of code, numbered from `first` in the version asked about: the `old` side of the
/// changes or the new one. Lines only the other version has are not numbered.
fn body(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rows: &[(Edit, impl AsRef<str>)],
    first: usize,
    old: bool,
) {
    let theirs = if old { Edit::Add } else { Edit::Del };
    let t = Tokens::get(ui.ctx());
    let mut number = first;
    let numbers: Vec<Option<usize>> = rows
        .iter()
        .map(|(edit, _)| {
            (*edit != theirs).then(|| {
                number += 1;
                number - 1
            })
        })
        .collect();
    let height = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink(false)
        .show_rows(ui, height, rows.len(), |ui, range| {
            for i in range {
                let (edit, line) = &rows[i];
                let (sign, back) = match edit {
                    Edit::Same => (' ', None),
                    Edit::Add => ('+', Some(t.diff_add_bg)),
                    Edit::Del => ('−', Some(t.diff_del_bg)),
                };
                let number = numbers[i].map_or(String::new(), |n| n.to_string());
                let mut line: String = line.as_ref().replace('\t', "    ");
                if let Some((cut, _)) = line.char_indices().nth(MAX_LINE) {
                    line.truncate(cut);
                    line.push('…');
                }
                let mut shown = RichText::new(format!("{number:>6} {sign} {line}")).monospace();
                if let Some(back) = back {
                    shown = shown.background_color(back);
                }
                ui.add(egui::Label::new(shown).extend());
            }
        });
}
