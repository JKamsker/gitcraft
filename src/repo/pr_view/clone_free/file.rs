//! One file of the pull request: its changes, or the whole of it after or before them, and what
//! was said on its lines.

use egui::{RichText, Ui};

use super::{CloneFreeReview, Intent, Pane, path_on, say};
use crate::forge::clone_free::ReadError;
use crate::git::ChangedFile;
use crate::i18n::{message, text};
use crate::pr_threads::Thread;
use crate::pull_request::{Block, DiffSide};
use crate::repo::diff::{self, DiffData};
use crate::repo::file_text;
use crate::repo::find::Source;
use crate::repo::pr_review::{LineTarget, PrAct};
use crate::repo::pr_view::blocks;
use crate::repo::widgets;
use crate::spinner::Spinner;
use crate::theme::{self, Tokens};
use crate::{git, icons};

/// The room the comments on a file take at most above it.
const THREADS_H: f32 = 240.0;
const PANES: [Pane; 3] = [
    Pane::Changes,
    Pane::Whole(DiffSide::Right),
    Pane::Whole(DiffSide::Left),
];

impl CloneFreeReview {
    pub(super) fn file_pane(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        let Some(open) = self.open.clone() else {
            return;
        };
        self.file_bar(ui, &open);
        self.threads(ui, &open);
        self.line_box(ui, &open);
        let Some(file) = self.opened().cloned() else {
            // It may be on a page not listed yet.
            let remedy = match &self.files_error {
                Some(error) => failed(ui, error, intent),
                None if self.next.is_some() => return spinner(ui),
                None if self.left_out() > 0 => {
                    return note(ui, text("clone-free-file-left-out"));
                }
                None => return note(ui, text("clone-free-file-not-listed")),
            };
            match remedy {
                Some(say::Remedy::Again) => self.more_files(ui.ctx()),
                Some(say::Remedy::Reload) => self.reload(ui.ctx()),
                None => {}
            }
            return;
        };
        match self.pane {
            Pane::Changes => self.changes(ui, &file, intent),
            Pane::Whole(side) => self.whole(ui, &file, side, intent),
        }
    }

    fn file_bar(&mut self, ui: &mut Ui, open: &str) {
        let t = Tokens::get(ui.ctx());
        egui::Frame::new()
            .fill(t.tab_strip)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if icons::small_button(ui, "arrow-left", text("clone-free-back")).clicked() {
                        self.open = None;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let on = PANES.iter().position(|pane| *pane == self.pane);
                        let labels = [
                            text("clone-free-changes"),
                            text("clone-free-after"),
                            text("clone-free-before"),
                        ];
                        if let Some(pane) = widgets::switch(ui, &labels, on.unwrap_or(0))
                            .and_then(|picked| PANES.get(picked))
                        {
                            self.pane = *pane;
                            self.goto = None;
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let path = RichText::new(open).font(theme::mono(12.0));
                            ui.add(egui::Label::new(path).truncate());
                        });
                    });
                });
            });
    }

    fn changes(&mut self, ui: &mut Ui, file: &ChangedFile, intent: &mut Option<Intent>) {
        if !self.patches.contains_key(&file.path) {
            // A line of it can still be shown in the file.
            if let Some(line) = self.goto.take() {
                self.show_in_file(ui, &line);
            }
            note(ui, why_no_patch(file));
            return;
        }
        let data = match self.drawn.get(&file.path) {
            None => return spinner(ui),
            Some(Ok(data)) => data,
            Some(Err(error)) => {
                if failed(ui, error, intent).is_some() {
                    self.drawn.forget(&file.path);
                }
                return;
            }
        };
        let line = self.goto.take();
        let at = line.as_ref().and_then(|line| row_of(data, line));
        let lines = self.lines_of(&file.path);
        let picked = diff::forge_patch_rows(ui, data, &file.path, at, lines.as_ref());
        if let Some(line) = line.filter(|_| at.is_none()) {
            self.show_in_file(ui, &line);
        }
        if let Some(line) = picked {
            self.speak(PrAct::OpenLine(line), ui.ctx());
        }
    }

    /// Goes to a line that isn't among those the patch shows, in the whole file.
    fn show_in_file(&mut self, ui: &Ui, line: &LineTarget) {
        self.pane = Pane::Whole(line.side);
        let row = usize::try_from(line.line).unwrap_or(1).saturating_sub(1);
        file_text::focus(ui.ctx(), text_id(self.id, &line.path, line.side), row);
    }

    fn whole(
        &mut self,
        ui: &mut Ui,
        file: &ChangedFile,
        side: DiffSide,
        intent: &mut Option<Intent>,
    ) {
        let Some(path) = path_on(file, side) else {
            let key = match side {
                DiffSide::Left => "clone-free-added",
                DiffSide::Right => "clone-free-deleted",
            };
            return note(ui, text(key));
        };
        let key = (path.to_owned(), side);
        match self.contents.get(&key) {
            None => spinner(ui),
            Some(Err(error)) => match failed(ui, error, intent) {
                Some(say::Remedy::Again) => self.contents.forget(&key),
                Some(say::Remedy::Reload) => self.reload(ui.ctx()),
                None => {}
            },
            Some(Ok(shown)) => {
                let source = || Source::File {
                    path: path.to_owned(),
                    rev: None,
                };
                file_text::show_text(
                    ui,
                    text_id(self.id, &file.path, side),
                    &shown.text,
                    &mut self.find,
                    source,
                    Err(text("clone-free-no-history")),
                    None,
                    None,
                );
            }
        }
    }

    /// What was said on lines of the file, to read, and to go to and answer.
    fn threads(&mut self, ui: &mut Ui, open: &str) {
        let Some(details) = &self.details else {
            return;
        };
        let threads: Vec<&Thread> = details
            .extras
            .threads
            .iter()
            .filter(|thread| thread.path == open)
            .collect();
        if !self.talk || self.talk_error.is_some() {
            let key = match self.talk_error {
                Some(_) => "clone-free-threads-failed",
                None => "clone-free-threads-loading",
            };
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| ui.weak(text(key)));
        }
        if threads.is_empty() {
            return;
        }
        let mut goto = None;
        let title = message("clone-free-threads", &[("count", threads.len().into())]);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                egui::CollapsingHeader::new(title)
                    .id_salt("clone-free-threads")
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt(("clone-free-threads", open))
                            .max_height(THREADS_H)
                            .show(ui, |ui| {
                                for thread in threads {
                                    let bodies = &self.thread_bodies;
                                    if one_thread(ui, thread, bodies, &mut self.markdown) {
                                        goto = target(thread);
                                    }
                                }
                            });
                    });
            });
        if let Some(line) = goto {
            self.open_file(open, Some(line.clone()));
            self.speak(PrAct::OpenLine(line), ui.ctx());
        }
    }
}

/// The line `thread` is on, if the file as shown still has it.
fn target(thread: &Thread) -> Option<LineTarget> {
    thread
        .line
        .filter(|_| !thread.outdated)
        .map(|line| LineTarget {
            path: thread.path.clone(),
            line,
            side: thread.side,
        })
}

/// One thread; returns whether its line was asked for.
fn one_thread(
    ui: &mut Ui,
    thread: &Thread,
    bodies: &std::collections::HashMap<String, Vec<Block>>,
    cache: &mut egui_commonmark::CommonMarkCache,
) -> bool {
    let t = Tokens::get(ui.ctx());
    let mut clicked = false;
    ui.push_id(&thread.id, |ui| {
        ui.horizontal_wrapped(|ui| {
            if let Some(line) = target(thread) {
                let label = message("clone-free-line", &[("line", line.line.into())]);
                clicked = ui.link(label).clicked();
            } else {
                let key = if thread.outdated {
                    "clone-free-outdated"
                } else {
                    "clone-free-whole-file"
                };
                ui.label(RichText::new(text(key)).color(t.text_faint));
            }
            if thread.resolved {
                ui.label(RichText::new(text("clone-free-resolved")).color(t.success));
            }
        });
        for comment in &thread.comments {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&comment.author).font(theme::medium(12.0)));
                ui.label(
                    RichText::new(git::relative_time(comment.at, git::now()))
                        .color(t.text_faint)
                        .small(),
                );
                if comment.pending {
                    let pending = text("repo-workflows-pr_review-comment-header-62a2fed3");
                    ui.label(RichText::new(pending).color(t.warning).small());
                }
            });
            if let Some(body) = bodies.get(&comment.id) {
                let width = ui.available_width();
                blocks(ui, cache, &comment.id, body, width);
            }
        }
        if thread.more_comments {
            ui.weak(text("clone-free-more-comments"));
        }
        ui.separator();
    });
    clicked
}

/// The row of the patch `line` is on.
pub(super) fn row_of(data: &DiffData, line: &LineTarget) -> Option<usize> {
    let number = u32::try_from(line.line).ok()?;
    data.lines.iter().position(|row| {
        let at = match line.side {
            DiffSide::Left => row.old,
            DiffSide::Right => row.new,
        };
        at == Some(number)
    })
}

/// Why the forge sent no patch of `file`.
pub(super) fn why_no_patch(file: &ChangedFile) -> &'static str {
    match file.status {
        'R' | 'C' => text("clone-free-renamed"),
        _ => text("clone-free-no-patch"),
    }
}

fn text_id(review: u64, path: &str, side: DiffSide) -> (u64, String, bool) {
    (review, path.to_owned(), side == DiffSide::Left)
}

fn failed(ui: &mut Ui, error: &ReadError, intent: &mut Option<Intent>) -> Option<say::Remedy> {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(24, 18))
        .show(ui, |ui| say::show(ui, error, intent))
        .inner
}

fn note(ui: &mut Ui, note: &str) {
    let t = Tokens::get(ui.ctx());
    ui.centered_and_justified(|ui| ui.label(RichText::new(note).color(t.text_dim)));
}

fn spinner(ui: &mut Ui) {
    ui.centered_and_justified(|ui| ui.add(Spinner::new()));
}
