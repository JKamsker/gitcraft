//! Under a diff of the pull request: the threads on a line and the comment being written on it,
//! and the marks in the diff's gutter that open them.

use std::collections::HashMap;

use egui::{Align2, RichText, Ui, pos2};
use egui_commonmark::CommonMarkCache;

use crate::git;
use crate::icons;
use crate::pr_post::Suggestion;
use crate::pr_threads::{Thread, ThreadComment};
use crate::pull_request::{Block, DiffSide, PrDetails};
use crate::repo::Action;
use crate::repo::diff::DiffData;
use crate::repo::pr_view::{self, PrView};
use crate::theme::{self, Tokens};

use super::lines::{current_line, suggestion_applies, suggestion_scope, thread_is_on};
use super::{LineTarget, Place, PrAct, PrDraft, error_label, pr_acts};

const THREAD_MAX_H: f32 = 260.0;

/// What the panel shows of a pull request.
pub(in crate::repo) struct LineView<'a> {
    /// `None` when it couldn't be read.
    pub details: Option<&'a PrDetails>,
    /// Where the threads of an earlier version are now, by thread.
    pub relocated: HashMap<String, LineTarget>,
    pub bodies: &'a HashMap<String, Vec<Block>>,
    pub suggestions: &'a HashMap<String, String>,
    pub markdown: &'a mut CommonMarkCache,
    /// A coding agent is at hand to send a thread to.
    pub agent: bool,
}

impl<'a> LineView<'a> {
    pub(in crate::repo) fn of(view: &'a mut PrView) -> Self {
        Self {
            relocated: view.relocations().cloned().unwrap_or_default(),
            details: view.details.as_ref().and_then(|d| d.as_ref().ok()),
            bodies: &view.thread_bodies,
            suggestions: &view.suggestions,
            markdown: &mut view.markdown,
            agent: true,
        }
    }
}

/// The panel under a diff: the threads on the line, and the comment being written on it.
/// `changes`: those shown above it, whose line a change can be suggested to.
pub(in crate::repo) fn line_panel(
    ui: &mut Ui,
    view: LineView<'_>,
    draft: &mut PrDraft,
    changes: Option<&DiffData>,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    let Some(target) = draft.target.clone() else {
        return;
    };
    let current = changes.and_then(|data| current_line(data, &target));
    let which = match target.side {
        DiffSide::Left => crate::i18n::text("repo-workflows-pr_review-line-panel-92567ea3"),
        DiffSide::Right => "",
    };
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::small_button(
                ui,
                "x",
                crate::i18n::text("repo-workflows-pr_review-line-panel-961b2a04"),
            )
            .clicked()
            {
                pr_acts(acts, PrAct::CloseLine);
            }
            let title = format!("{}:{}{which}", target.path, target.line);
            ui.add(
                egui::Label::new(
                    RichText::new(&title)
                        .font(theme::mono(11.5))
                        .color(t.text_dim),
                )
                .truncate(),
            )
            .on_hover_text(title);
        });
    });
    let threads = threads(ui, view, draft, &target, acts);
    ui.add_space(4.0);
    // A thread on the line takes the reply; on a line without one, a new one starts.
    let hint = if threads.reply_to.is_some() {
        crate::i18n::text("repo-workflows-pr_review-line-panel-b1446b7b")
    } else {
        crate::i18n::text("repo-workflows-pr_review-line-panel-8ee64204")
    };
    let field = ui.add_enabled(
        !draft.posting,
        egui::TextEdit::multiline(&mut draft.line_text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .desired_rows(2),
    );
    if std::mem::take(&mut draft.focus_line) {
        field.request_focus();
    }
    error_label(ui, draft.error_at(Place::Line));
    ui.horizontal_wrapped(|ui| line_buttons(ui, draft, &threads, current, acts));
}

/// What the comment being written on a line can do: go to its thread, or start one.
fn line_buttons(
    ui: &mut Ui,
    draft: &mut PrDraft,
    threads: &ThreadsShown,
    current: Option<&str>,
    acts: &mut Vec<Action>,
) {
    let can_send = !draft.line_text.trim().is_empty() && !draft.posting;
    match &threads.reply_to {
        Some(thread) => {
            if ui
                .add_enabled(
                    can_send,
                    egui::Button::new(crate::i18n::text(
                        "repo-workflows-pr_review-line-buttons-c253f451",
                    )),
                )
                .clicked()
            {
                pr_acts(acts, PrAct::Reply(thread.clone()));
            }
        }
        None => {
            // A review started now couldn't be sent from a page without a review box.
            if threads.pending_supported
                && (threads.open || threads.pending_exists)
                && ui
                    .add_enabled(
                        can_send,
                        egui::Button::new(crate::i18n::text(
                            "repo-workflows-pr_review-line-buttons-24cfb78f",
                        )),
                    )
                    .on_hover_text(crate::i18n::text(
                        "repo-workflows-pr_review-line-buttons-0333c2f4",
                    ))
                    .clicked()
            {
                pr_acts(acts, PrAct::AddPending);
            }
            let now = can_send && !threads.pending_exists;
            let comment_now = ui.add_enabled(
                now,
                egui::Button::new(crate::i18n::text(
                    "repo-workflows-pr_review-line-buttons-1fe34090",
                )),
            );
            if comment_now.clicked() {
                pr_acts(acts, PrAct::PostLineNow);
            }
            if threads.pending_exists {
                comment_now.on_disabled_hover_text(crate::i18n::text(
                    "repo-workflows-pr_review-line-buttons-d460759a",
                ));
            }
        }
    }
    // While the text is being sent it is cleared once it has been: what's added now would go.
    if let Some(line) = current.filter(|_| threads.open)
        && ui
            .add_enabled(
                !draft.posting,
                egui::Button::new(crate::i18n::text(
                    "repo-workflows-pr_review-line-buttons-9d793402",
                )),
            )
            .on_hover_text(crate::i18n::text(
                "repo-workflows-pr_review-line-buttons-a75c6121",
            ))
            .clicked()
    {
        if !draft.line_text.is_empty() && !draft.line_text.ends_with('\n') {
            draft.line_text.push('\n');
        }
        draft
            .line_text
            .push_str(&format!("```suggestion\n{line}\n```\n"));
        draft.focus_line = true;
    }
    if draft.posting {
        ui.add(crate::spinner::Spinner::new());
    }
}

struct ThreadsShown {
    /// The thread a reply goes to.
    reply_to: Option<String>,
    pending_exists: bool,
    /// The pull request is still going.
    open: bool,
    pending_supported: bool,
}

/// The threads on `target`.
fn threads(
    ui: &mut Ui,
    view: LineView<'_>,
    draft: &PrDraft,
    target: &LineTarget,
    acts: &mut Vec<Action>,
) -> ThreadsShown {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width() - 16.0;
    let mut shown = ThreadsShown {
        reply_to: None,
        pending_exists: false,
        open: false,
        pending_supported: false,
    };
    let Some(details) = view.details else {
        return shown;
    };
    let extras = &details.extras;
    let forge = details.forge.map_or(
        crate::i18n::text("repo-workflows-pr_review-threads-6550d01e"),
        crate::forge::Forge::name,
    );
    shown.pending_supported = extras.review_features.pending;
    shown.pending_exists = extras.pending_review.is_some();
    shown.open = details.state == "OPEN";
    let open = shown.open;
    let LineView {
        relocated,
        bodies,
        suggestions,
        markdown,
        agent,
        ..
    } = view;
    egui::ScrollArea::vertical()
        .id_salt("pr-line-thread")
        .max_height(THREAD_MAX_H)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for thread in extras.threads.iter().filter(|th| {
                thread_is_on(th, &target.path, target.side, target.line)
                    || relocated.get(&th.id) == Some(target)
            }) {
                if relocated.contains_key(&thread.id) {
                    ui.label(crate::i18n::text(
                        "repo-workflows-pr_review-threads-c73affa9",
                    ));
                }
                if thread.can_reply && shown.reply_to.is_none() {
                    shown.reply_to = Some(thread.id.clone());
                }
                if agent
                    && ui
                        .small_button(crate::i18n::text(
                            "repo-workflows-pr_review-threads-77a860cb",
                        ))
                        .on_hover_text(crate::i18n::text(
                            "repo-workflows-pr_review-threads-60d238f1",
                        ))
                        .clicked()
                {
                    let comments: Vec<(String, String)> = thread
                        .comments
                        .iter()
                        .map(|c| (c.author.clone(), c.body.clone()))
                        .collect();
                    acts.push(Action::Agent(crate::repo::agents::AgentAct::Send(
                        crate::agent::handoff::thread_message(&thread.path, thread.line, &comments),
                        crate::i18n::text("repo-workflows-pr_review-threads-9a4877af"),
                    )));
                }
                for comment in &thread.comments {
                    comment_header(ui, comment);
                    if let Some(body) = bodies.get(&comment.id) {
                        pr_view::blocks(ui, markdown, &comment.id, body, width);
                    }
                    let suggestion = suggestions.get(&comment.id).filter(|_| {
                        extras.review_features.apply_suggestions
                            && suggestion_applies(thread, comment.pending, open)
                    });
                    if let Some(text) = suggestion
                        && extras.can_write()
                        && let Some(line) = thread.line
                    {
                        apply_suggestion(ui, thread, comment, text, line, draft, acts);
                    }
                    ui.add_space(6.0);
                }
                if thread.more_comments {
                    ui.label(
                        RichText::new(crate::i18n::message(
                            "repo-workflows-pr_review-threads-98aa61f2",
                            &[("forge", (forge).into())],
                        ))
                        .color(t.text_faint)
                        .small(),
                    );
                }
                ui.horizontal(|ui| resolve_buttons(ui, thread, draft, acts));
                ui.add_space(6.0);
            }
        });
    shown
}

/// Who wrote a comment of a thread, and when.
fn comment_header(ui: &mut Ui, comment: &ThreadComment) {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(&comment.author).font(theme::medium(12.0)));
        ui.label(
            RichText::new(git::relative_time(comment.at, git::now()))
                .color(t.text_faint)
                .small(),
        );
        if comment.pending {
            ui.label(
                RichText::new(crate::i18n::text(
                    "repo-workflows-pr_review-comment-header-62a2fed3",
                ))
                .color(t.accent_fg)
                .small(),
            );
        }
    });
}

/// The button that commits the suggestion `text` of `comment`, which ends at `line`.
fn apply_suggestion(
    ui: &mut Ui,
    thread: &Thread,
    comment: &ThreadComment,
    text: &str,
    line: u64,
    draft: &PrDraft,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    let start = thread.start_line.unwrap_or(line);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !draft.posting,
                egui::Button::new(crate::i18n::text(
                    "repo-workflows-pr_review-apply-suggestion-2ca103b5",
                )),
            )
            .on_hover_text(crate::i18n::text(
                "repo-workflows-pr_review-apply-suggestion-d1083ab3",
            ))
            .clicked()
        {
            pr_acts(
                acts,
                PrAct::ApplySuggestion {
                    thread: thread.id.clone(),
                    suggestion: Suggestion {
                        path: thread.path.clone(),
                        start,
                        end: line,
                        text: text.to_owned(),
                        author: comment.author.clone(),
                    },
                },
            );
        }
        ui.label(
            RichText::new(suggestion_scope(start, line))
                .color(t.text_faint)
                .small(),
        );
    });
}

/// Whether the thread is resolved, and the buttons that change it.
fn resolve_buttons(ui: &mut Ui, thread: &Thread, draft: &PrDraft, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    if thread.resolved {
        ui.label(
            RichText::new(crate::i18n::text(
                "repo-workflows-pr_review-resolve-buttons-5be3c2c8",
            ))
            .color(t.success)
            .small(),
        );
    }
    if thread.can_resolve
        && ui
            .add_enabled(
                !draft.posting,
                egui::Button::new(crate::i18n::text(
                    "repo-workflows-pr_review-resolve-buttons-c8f193b3",
                )),
            )
            .clicked()
    {
        pr_acts(acts, PrAct::SetResolved(thread.id.clone(), true));
    }
    if thread.can_unresolve
        && ui
            .add_enabled(
                !draft.posting,
                egui::Button::new(crate::i18n::text(
                    "repo-workflows-pr_review-resolve-buttons-ecae00bf",
                )),
            )
            .clicked()
    {
        pr_acts(acts, PrAct::SetResolved(thread.id.clone(), false));
    }
}

/// A diff line's gutter: how many comments it has, or a `+` while the pointer is on it.
pub(in crate::repo) fn paint_gutter_mark(
    ui: &Ui,
    rect: egui::Rect,
    count: Option<usize>,
    hovered: bool,
    active: bool,
) {
    let t = Tokens::get(ui.ctx());
    let center = pos2(rect.left() + 9.0, rect.center().y);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if let Some(count) = count {
        painter.circle_filled(center, 7.0, t.accent);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            crate::i18n::number(count),
            theme::medium(9.5),
            t.accent_text,
        );
    } else if hovered || active {
        painter.circle_filled(center, 7.0, t.accent);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            "+",
            theme::semibold(12.0),
            t.accent_text,
        );
    }
}
