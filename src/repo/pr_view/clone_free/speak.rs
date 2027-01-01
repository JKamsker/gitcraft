//! What the user says on the pull request: a comment on its page, a review, threads on lines.
//! What is only typed is a draft, kept on disk as a repository's are; what is sent goes to the
//! forge in the background, one thing at a time, and the conversation is read again after it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Context, Ui};

use super::work::{Ask, submit};
use super::{CloneFreeReview, Intent, say};
use crate::drafts::{self, RepoDrafts};
use crate::forge::clone_free::{ReadError, Source};
use crate::i18n::{message, text};
use crate::repo::pr_review::{self, DiffReview, LineView, Posted, PrAct};
use crate::repo::{Action, DraftShape};
use crate::theme::Tokens;

/// Something on its way to the forge.
pub(super) struct Sending {
    what: Posted,
    answer: Receiver<Result<(), String>>,
}

/// What the drafts of `source`'s pull request are kept under: no folder is called that.
pub(super) fn key(source: &Source) -> PathBuf {
    PathBuf::from(source.web_url().to_lowercase())
}

impl CloneFreeReview {
    /// The review of `source`'s pull request, with what was typed on it last time and not sent.
    pub(crate) fn open(source: Source) -> Self {
        let mut review = Self::new(source);
        match drafts::load(&review.kept_as) {
            Ok(mut kept) => {
                if let Some(typed) = kept.pull_requests.remove(&review.source.number) {
                    review.draft.restore(typed);
                }
            }
            Err(e) => {
                review.notice = Some((message("repo-core-4076", &[("e", e.into())]), true));
            }
        }
        review
    }

    /// What is typed and not sent, and what it is kept under.
    pub(crate) fn drafts(&self) -> (PathBuf, RepoDrafts) {
        // A line restored and not looked at since keeps the head it came with.
        let head = self.draft.line_head.as_deref();
        let head = head.or(self.version.as_ref().map(|version| version.head.as_str()));
        let typed = self.draft.text(head);
        let drafts = RepoDrafts {
            pull_requests: typed.map(|t| (self.source.number, t)).into_iter().collect(),
            ..Default::default()
        };
        (self.kept_as.clone(), drafts)
    }

    pub(crate) fn draft_shape(&self) -> (PathBuf, DraftShape) {
        let shape = DraftShape::of_review(self.draft.boxes_with_text());
        (self.kept_as.clone(), shape)
    }

    /// Whether something is typed and not sent, or on its way.
    pub(crate) fn unsent(&self) -> bool {
        self.draft.has_text() || self.sending.is_some()
    }

    /// Whether something is on its way, which goes on without the tab.
    pub(crate) fn is_sending(&self) -> bool {
        self.sending.is_some()
    }

    /// Takes in what became of something sent, whether the tab shows or not. What to say of
    /// it, and whether that is an error.
    pub(crate) fn poll(&mut self, ctx: &Context) -> Option<(String, bool)> {
        self.take_sent(ctx);
        self.notice.take()
    }

    /// Whether what it takes to write a review is known: the conversation was read with its
    /// threads, and so with the review that may have been started elsewhere. What was read
    /// before something was sent doesn't count: a review thrown away for having one comment
    /// could have another by now.
    fn reviewable(&self) -> bool {
        self.talk
            && (!self.stale || self.draft.posting)
            && self
                .details
                .as_ref()
                .is_some_and(|details| !details.extras.pr_id.is_empty())
    }

    /// Does what a box or a thread asked for.
    pub(super) fn speak(&mut self, act: PrAct, ctx: &Context) {
        let Some(act) = self.draft.act(act) else {
            return;
        };
        let Some(details) = self.details.as_ref().filter(|_| self.talk) else {
            return;
        };
        let Some((what, job)) = self.draft.start(act, details) else {
            return;
        };
        let (tx, answer) = channel();
        let (source, details, repaint) = (self.source.clone(), details.clone(), ctx.clone());
        let job = Box::new(move || {
            let sent = source.say(&details, job).map_err(|error| match error {
                ReadError::Other(why) => why,
                ReadError::Cancelled => text("clone-free-send-stopped").to_owned(),
                error => say::words(&error),
            });
            let _ = tx.send(sent);
            repaint.request_repaint();
        });
        // Nothing cancels it, closing the tab neither: half of it may be there already.
        match submit(&Default::default(), job) {
            Ok(()) => self.sending = Some(Sending { what, answer }),
            Err(error) => self.sent(what, Err(error), ctx),
        }
    }

    /// Takes in the answer to what was sent, if it came.
    pub(super) fn take_sent(&mut self, ctx: &Context) {
        if let Some(sending) = &self.sending {
            let what = sending.what;
            let result = match sending.answer.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err(text("clone-free-send-stopped").to_owned()))
                }
            };
            if let Some(result) = result {
                self.sending = None;
                self.sent(what, result, ctx);
            }
        }
        // However the reading after it ended: another one is the user's to ask for.
        if !self.waits(|ask| matches!(ask, Ask::Overview | Ask::Conversation)) {
            self.draft.settle(None);
        }
    }

    fn sent(&mut self, what: Posted, result: Result<(), String>, ctx: &Context) {
        let failed = result.as_ref().err().cloned();
        let Some(outcome) = self.draft.posted(what, result) else {
            // Said by the window too: the box with the error may not show any more.
            self.notice = failed.map(|error| (error, true));
            return;
        };
        self.notice = Some(outcome);
        self.stale = true;
        // Until the page shows the new state, anything sent would go by the old one.
        self.draft.posting = true;
        self.draft.settling = Some(0);
        // One asked for before may have been answered before this was there.
        self.pending.retain(|p| p.ask != Ask::Conversation);
        self.ask(Ask::Conversation, ctx);
    }

    /// Under the files: the review being written. What's pending stays to send or discard,
    /// whatever has become of the pull request.
    pub(super) fn review_box(
        &mut self,
        ui: &mut Ui,
        intent: &mut Option<Intent>,
        acts: &mut Vec<Action>,
    ) {
        let known = self.reviewable();
        if self.stale && !known {
            self.not_current(ui, intent);
            return;
        }
        let Some(details) = self.details.as_ref().filter(|_| known) else {
            return;
        };
        let open = details.state == "OPEN";
        if !open && details.extras.pending_review.is_none() {
            return;
        }
        let own = crate::pr_post::is_own(&details.author, details.extras.viewer.as_deref());
        let t = Tokens::get(ui.ctx());
        egui::Panel::bottom("clone_free_review")
            .frame(boxed(&t))
            .show(ui, |ui| {
                pr_review::review_box(ui, &mut self.draft, &details.extras, own, open, acts);
            });
    }

    /// In the review's place while what was sent couldn't be read again: why, and what helps.
    fn not_current(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        let Some(error) = &self.talk_error else {
            return;
        };
        let t = Tokens::get(ui.ctx());
        let remedy = egui::Panel::bottom("clone_free_review")
            .frame(boxed(&t))
            .show(ui, |ui| {
                ui.label(text("clone-free-not-current"));
                say::show(ui, error, intent)
            })
            .inner;
        match remedy {
            Some(say::Remedy::Again) => {
                self.talk_error = None;
                self.ask(Ask::Conversation, ui.ctx());
            }
            Some(say::Remedy::Reload) => self.reload(ui.ctx()),
            None => {}
        }
    }

    /// What the lines of `path` need to take comments, if they do.
    pub(super) fn lines_of(&self, path: &str) -> Option<DiffReview> {
        let details = self.details.as_ref().filter(|_| self.reviewable())?;
        let target = self.draft.target.as_ref();
        Some(DiffReview::new(&details.extras.threads, path, target))
    }

    /// Under the file at `path`: the threads on the line picked, and what is written on it.
    pub(super) fn line_box(&mut self, ui: &mut Ui, path: &str) {
        let shown = self.draft.target.as_ref().is_some_and(|t| t.path == path);
        if !shown || !self.reviewable() {
            return;
        }
        let escape =
            |ui: &Ui| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !egui::Popup::is_any_open(ui.ctx()) && escape(ui) {
            self.speak(PrAct::CloseLine, ui.ctx());
            return;
        }
        let t = Tokens::get(ui.ctx());
        let mut acts = Vec::new();
        let changes = self.drawn.get(&path.to_owned());
        let changes = changes.and_then(|drawn| drawn.as_ref().ok());
        let view = LineView {
            details: self.details.as_ref(),
            relocated: Default::default(),
            bodies: &self.thread_bodies,
            // To commit one takes a checkout, as any other change does.
            suggestions: &Default::default(),
            markdown: &mut self.markdown,
            agent: false,
        };
        let draft = &mut self.draft;
        egui::Panel::bottom("clone_free_line")
            .frame(boxed(&t))
            .show(ui, |ui| {
                pr_review::line_panel(ui, view, draft, changes, &mut acts);
            });
        self.act(ui.ctx(), acts);
    }
}

fn boxed(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.card)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .stroke(egui::Stroke::new(1.0, t.separator))
}

/// For the tests of the window.
#[cfg(test)]
impl CloneFreeReview {
    /// Has the comment typed be on its way; what is sent here is what became of it.
    pub(crate) fn sending_comment(&mut self) -> std::sync::mpsc::Sender<Result<(), String>> {
        let (tx, answer) = channel();
        self.draft.posting = true;
        let what = Posted::Comment;
        self.sending = Some(Sending { what, answer });
        tx
    }

    pub(crate) fn comment_mut(&mut self) -> &mut String {
        &mut self.draft.comment
    }
}
