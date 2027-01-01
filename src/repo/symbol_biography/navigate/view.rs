//! The page of a name followed at a revision.
mod definitions;

use super::{Navigation, SymbolAct, Tab};
use crate::git::investigations::dossier::Seed;
use crate::git::investigations::symbols::navigate::{Answer, Ask, Limits, Reference, Use, Why};
use crate::i18n::{message, text};
use crate::repo::{Action, RepoTab, short};
use crate::theme::Tokens;
use definitions::definitions;
use egui::{RichText, Ui};

/// At most so many files are listed among what was not analysed.
const MAX_LISTED: usize = 200;

/// What a frame of the page asks for.
enum Wish {
    Find(Ask),
    Tab(Tab),
    Choose(usize),
    Whole(bool),
    Cancel,
    Open(Seed),
    OpenFile(String),
}

impl RepoTab {
    pub(in crate::repo::symbol_biography) fn symbol_navigation_view(
        &mut self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
    ) {
        let page = &mut self.symbols.navigation;
        let mut wishes = Vec::new();
        ui.horizontal_wrapped(|ui| {
            ui.heading(text("symbol-nav-title"));
            if ui.button(text("symbol-nav-close")).clicked() {
                acts.push(Action::Symbols(SymbolAct::Close));
            }
        });
        form(ui, page, &mut wishes);
        ui.small(text("symbol-nav-inferred"));
        match &page.result {
            Some(Err(error)) => {
                ui.colored_label(
                    Tokens::get(ui.ctx()).danger,
                    crate::git::display_error(&crate::forge::inbox::display_error(error)),
                );
            }
            Some(Ok(answer)) => found(ui, page, answer, &mut wishes),
            None => {}
        }
        for wish in wishes {
            match wish {
                Wish::Find(ask) => {
                    let tab = page.tab;
                    page.find(&self.path, ask, tab);
                }
                Wish::Tab(tab) => page.tab = tab,
                Wish::Choose(i) => page.chosen = i,
                Wish::Whole(whole) => page.whole = whole,
                Wish::Cancel => {
                    page.reader.cancel();
                    page.result = Some(Err(text("symbol-nav-stopped").to_owned()));
                }
                Wish::Open(seed) => {
                    acts.push(Action::OpenPinnedFileLine(seed));
                    acts.push(Action::Symbols(SymbolAct::Opened));
                }
                Wish::OpenFile(path) => {
                    if let Some(Ok(answer)) = &page.result {
                        acts.push(Action::FileView(
                            crate::repo::file_view::FileViewAct::Open {
                                path,
                                rev: Some(answer.rev.clone()),
                                tab: crate::repo::file_view::FileTab::File,
                            },
                        ));
                        acts.push(Action::Symbols(SymbolAct::Opened));
                    }
                }
            }
        }
    }
}

fn form(ui: &mut Ui, page: &mut Navigation, wishes: &mut Vec<Wish>) {
    ui.horizontal_wrapped(|ui| {
        let mut entered = false;
        for (label, value, width, limit) in [
            ("symbol-nav-revision", &mut page.rev, 150.0, 256),
            ("symbol-nav-name", &mut page.name, 220.0, 200),
        ] {
            let label = ui.label(text(label));
            let field = ui
                .add(
                    egui::TextEdit::singleline(value)
                        .desired_width(width)
                        .char_limit(limit),
                )
                .labelled_by(label.id);
            entered |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        }
        let ready = !page.rev.trim().is_empty() && !page.name.trim().is_empty();
        let find = ui.add_enabled(ready, egui::Button::new(text("symbol-nav-find")));
        if ready && (find.clicked() || entered) {
            let (rev, name) = (page.rev.trim().to_owned(), page.name.trim().to_owned());
            // Another name of the same version stays in its language and its diff.
            let from = page.ask.as_ref().filter(|ask| ask.rev == rev);
            wishes.push(Wish::Find(Ask {
                name,
                rev,
                path: from.and_then(|ask| ask.path.clone()),
                at: None,
                other: from.and_then(|ask| ask.other.clone()),
                old: from.is_some_and(|ask| ask.old),
            }));
        }
        if page.reader.busy() {
            ui.add(crate::spinner::Spinner::new());
            if ui.button(text("symbol-nav-cancel")).clicked() {
                wishes.push(Wish::Cancel);
            }
        }
    });
}

fn found(ui: &mut Ui, page: &Navigation, answer: &Answer, wishes: &mut Vec<Wish>) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        let rev = short(&answer.rev).to_owned();
        let at = match &page.ask {
            Some(ask) if ask.old => "symbol-nav-at-old",
            Some(ask) if ask.other.is_some() => "symbol-nav-at-new",
            _ => "symbol-nav-at",
        };
        ui.label(message(at, &[("rev", rev.into())]));
        if let (Some(ask), Some(other)) = (&page.ask, &answer.other)
            && let Some((_, path)) = &ask.other
        {
            let rev = short(&other.rev).to_owned();
            if ui
                .button(message("symbol-nav-swap", &[("rev", rev.into())]))
                .on_hover_text(text("symbol-nav-swap-hint"))
                .clicked()
            {
                wishes.push(Wish::Find(Ask {
                    name: ask.name.clone(),
                    rev: other.rev.clone(),
                    // `None` still searches every language.
                    path: ask.path.as_ref().map(|_| path.clone()),
                    at: None,
                    other: Some((
                        answer.rev.clone(),
                        ask.path.as_ref().unwrap_or(path).clone(),
                    )),
                    old: !ask.old,
                }));
            }
        }
        for (tab, label, count) in [
            (
                Tab::Definitions,
                "symbol-nav-definitions",
                answer.definitions.len(),
            ),
            (
                Tab::References,
                "symbol-nav-references-count",
                answer.references.len(),
            ),
        ] {
            let label = message(label, &[("count", count.into())]);
            if ui.selectable_label(page.tab == tab, label).clicked() {
                wishes.push(Wish::Tab(tab));
            }
        }
    });
    if let Some(function) = &answer.local {
        ui.label(if function.is_empty() {
            text("symbol-nav-local-unnamed").to_owned()
        } else {
            message("symbol-nav-local", &[("function", function.clone().into())])
        });
    }
    limits(ui, &t, &answer.limits, wishes);
    ui.separator();
    match page.tab {
        Tab::Definitions => definitions(ui, page, answer, wishes),
        Tab::References => references(ui, &t, page.searches, answer, wishes),
    }
}

/// What the search left out: in the colour of a warning when a definition may be in it.
fn limits(ui: &mut Ui, t: &Tokens, limits: &Limits, wishes: &mut Vec<Wish>) {
    let mut lines = Vec::new();
    for (id, count) in [
        ("symbol-nav-beyond", limits.beyond),
        ("symbol-nav-cut", limits.cut + limits.unseen),
        ("symbol-nav-shadowed", limits.shadowed),
        ("symbol-nav-in-text", limits.in_text),
    ] {
        if count > 0 {
            lines.push(message(id, &[("count", count.into())]));
        }
    }
    let files = limits.unread.len() + limits.broken.len() + limits.other_language.len();
    let read = message("symbol-nav-read", &[("count", limits.read.into())]);
    if lines.is_empty() && files == 0 {
        ui.small(read);
        return;
    }
    let title = message(
        "symbol-nav-limits",
        &[("read", read.into()), ("count", files.into())],
    );
    let color = if limits.partial() {
        t.warning
    } else {
        t.text_dim
    };
    egui::CollapsingHeader::new(RichText::new(title).color(color))
        .id_salt("symbol-nav-limits")
        .show(ui, |ui| {
            for line in lines {
                ui.label(line);
            }
            // Counted above; put into words only here, where they are seen.
            let hidden = files.saturating_sub(MAX_LISTED);
            egui::ScrollArea::vertical()
                .id_salt("symbol-nav-files")
                .max_height(140.0)
                .show(ui, |ui| {
                    for (path, why) in left_out(limits).take(MAX_LISTED) {
                        ui.horizontal(|ui| {
                            if ui.link(path).clicked() {
                                wishes.push(Wish::OpenFile(path.to_owned()));
                            }
                            ui.weak(why);
                        });
                    }
                    if hidden > 0 {
                        ui.weak(message(
                            "symbol-nav-more-files",
                            &[("count", hidden.into())],
                        ));
                    }
                });
        });
}

/// The files not (fully) analysed, and why.
fn left_out(limits: &Limits) -> impl Iterator<Item = (&str, String)> {
    let unread = limits.unread.iter().map(|(path, why)| {
        let why = text(match why {
            Why::TooBig => "symbol-nav-too-big",
            Why::NotText => "symbol-nav-not-text",
            Why::Path => "symbol-nav-odd-path",
            Why::Missing => "symbol-nav-missing-object",
            Why::Parse => "symbol-nav-not-parsed",
        });
        (path.as_str(), why.to_owned())
    });
    let broken = limits.broken.iter();
    let broken = broken.map(|path| (path.as_str(), text("symbol-nav-broken").to_owned()));
    let others = limits.other_language.iter().map(|(path, count)| {
        let why = message("symbol-nav-other-language", &[("count", (*count).into())]);
        (path.as_str(), why)
    });
    unread.chain(broken).chain(others)
}

fn references(ui: &mut Ui, t: &Tokens, search: u64, answer: &Answer, wishes: &mut Vec<Wish>) {
    if answer.references.is_empty() {
        ui.label(text(if answer.limits.partial() {
            "symbol-nav-unused-partial"
        } else {
            "symbol-nav-unused"
        }));
        return;
    }
    // A heading before the first of each kind; they are sorted by it.
    enum Row<'a> {
        Heading(Use, usize),
        Reference(&'a Reference),
    }
    let mut rows = Vec::new();
    for group in answer.references.chunk_by(|a, b| a.kind == b.kind) {
        rows.push(Row::Heading(group[0].kind, group.len()));
        rows.extend(group.iter().map(Row::Reference));
    }
    egui::ScrollArea::both()
        .id_salt(("symbol-nav-references", search))
        .auto_shrink(false)
        .show_rows(ui, ui.spacing().interact_size.y, rows.len(), |ui, range| {
            for row in &rows[range] {
                match row {
                    Row::Heading(kind, count) => {
                        let id = match kind {
                            Use::Call => "symbol-nav-calls",
                            Use::Import => "symbol-nav-imports",
                            Use::Other => "symbol-nav-uses",
                        };
                        ui.strong(message(id, &[("count", (*count).into())]));
                    }
                    Row::Reference(r) => {
                        ui.horizontal(|ui| {
                            if ui.link(format!("{}:{}", r.path, r.line)).clicked() {
                                wishes.push(Wish::Open(Seed {
                                    commit: answer.rev.clone(),
                                    path: r.path.clone(),
                                    line: r.line,
                                }));
                            }
                            if let Some(inside) = &r.inside {
                                ui.label(RichText::new(inside).color(t.text_dim));
                            }
                            ui.add(egui::Label::new(RichText::new(&r.text).monospace()).extend());
                        });
                    }
                }
            }
        });
}
