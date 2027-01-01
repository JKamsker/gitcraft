//! The tab's drafts of pull requests: what the page asks for, sent on a thread of its own, and
//! what becomes of the draft once the answer comes. What a [`PrDraft`] does itself is the same
//! for a pull request reviewed without a clone (`pr_view::clone_free`), which is in no tab here.

use crate::pr_post::{LineComment, Target};
use crate::pull_request::PrDetails;
use crate::repo::messages::spawn_or;
use crate::repo::{Action, DiffKey, Msg, RepoTab};

use super::lines::DiffReview;
use super::{Posted, PrAct, PrDraft};

/// Something to send, on a thread of its own.
pub(in crate::repo) type PostJob = Box<dyn FnOnce(&dyn Target) -> Result<(), String> + Send>;

impl PrDraft {
    /// Does what only changes the draft; gives back what has to be sent.
    pub(in crate::repo) fn act(&mut self, act: PrAct) -> Option<PrAct> {
        match act {
            PrAct::OpenLine(target) => {
                // The text being sent is only cleared once it has been, so it stays where it is.
                if !self.posting {
                    self.target = Some(target);
                    self.line_head = None;
                    self.focus_line = true;
                }
            }
            PrAct::CloseLine => self.target = None,
            PrAct::StartDismiss(review) => self.dismissing = Some(review),
            PrAct::CancelDismiss => {
                self.dismissing = None;
                self.dismiss_text.clear();
            }
            PrAct::AskMerge => {
                self.confirm_merge = true;
                self.reveal_merge = true;
            }
            PrAct::CancelMerge => self.confirm_merge = false,
            act => return Some(act),
        }
        None
    }

    /// What `act` sends of this draft, which then waits for the answer. `None` for what sends
    /// nothing, and while something else is on its way: what's shown may be about to change
    /// with the answer.
    pub(in crate::repo) fn start(
        &mut self,
        act: PrAct,
        details: &PrDetails,
    ) -> Option<(Posted, PostJob)> {
        if self.posting {
            return None;
        }
        let job = post_job(act, self, details)?;
        self.posting = true;
        self.error = None;
        Some(job)
    }

    /// The answer to `what`: what to say of it and whether that is an error, when the pull
    /// request has to be read again too.
    pub(in crate::repo) fn posted(
        &mut self,
        what: Posted,
        result: Result<(), String>,
    ) -> Option<(String, bool)> {
        self.posting = false;
        match result {
            Ok(()) => {
                self.sent(what);
                Some((what.done().to_owned(), false))
            }
            Err(e) => {
                self.error = Some((what.place(), e.clone()));
                // Said here too, as the box with the error goes if it was merged after all.
                what.catches_up_after_failure().then_some((e, true))
            }
        }
    }
}

impl RepoTab {
    fn pr_draft(&mut self) -> Option<&mut PrDraft> {
        let number = self.pr_view.as_ref()?.number;
        Some(self.pr_drafts.edit(number))
    }

    /// Whether any pull request has something typed and not sent.
    pub(in crate::repo) fn has_pr_draft(&self) -> bool {
        self.pr_drafts.has_text()
    }

    /// The review of the diff `key`, if it belongs to the pull request shown.
    pub(in crate::repo) fn diff_review(&self, key: &DiffKey) -> Option<DiffReview> {
        let view = self.pr_view.as_ref()?;
        let details = view.details.as_ref()?.as_ref().ok()?;
        let files = view.files.as_ref()?.as_ref().ok()?;
        let DiffKey::Range {
            from,
            to: Some(to),
            path,
        } = key
        else {
            return None;
        };
        // While new commits are being fetched, the file shown isn't the one comments would go on.
        if *from != files.from || *to != files.to || files.to != details.head_oid {
            return None;
        }
        let target = self
            .pr_drafts
            .of(view.number)
            .and_then(|d| d.target.as_ref());
        let mut review = DiffReview::new(&details.extras.threads, path, target);
        for (id, target) in view.relocations().into_iter().flatten() {
            if target.path == *path {
                let count = details
                    .extras
                    .threads
                    .iter()
                    .find(|t| &t.id == id)
                    .map_or(0, |t| t.comments.len());
                let spot = (target.side, target.line);
                *review.marks.entry(spot).or_insert(0) += count;
            }
        }
        Some(review)
    }

    /// Whether a thread is open under a diff, which `Esc` then closes first.
    pub(in crate::repo) fn line_comment_open(&self) -> bool {
        self.diff
            .as_ref()
            .and_then(|diff| self.diff_review(&diff.key))
            .is_some_and(|review| review.target.is_some())
    }

    /// The page of the pull request shown is being left.
    pub(in crate::repo) fn leave_pr(&mut self) {
        let number = self.pr_view.as_ref().map(|view| view.number);
        if let Some(draft) = number.and_then(|number| self.pr_drafts.started(number)) {
            draft.left();
        }
    }

    /// Leaves the page of the pull request shown, whatever is shown instead.
    pub(in crate::repo) fn close_pr(&mut self) {
        self.leave_pr();
        self.pr_view = None;
    }

    /// A post waiting for the page of `number` to be read again waits for its newest read.
    pub(in crate::repo) fn pr_read_again(&mut self, number: u64, request: u64) {
        if let Some(draft) = self.pr_drafts.started(number)
            && draft.settling.is_some()
        {
            draft.settling = Some(request);
        }
    }

    /// Does what the page, the review box or a thread asked for.
    pub(in crate::repo) fn pr_act(&mut self, act: PrAct, ctx: &egui::Context) {
        let to_send = self.pr_draft().and_then(|draft| draft.act(act));
        if let Some(act) = to_send {
            self.pr_send(act, ctx);
        }
    }

    fn pr_send(&mut self, act: PrAct, ctx: &egui::Context) {
        let Some(view) = &self.pr_view else {
            return;
        };
        let Some(Ok(details)) = &view.details else {
            return;
        };
        let Some(hosting) = self.hosting.clone() else {
            return;
        };
        let Some(pages) = hosting.forge.provider().pages() else {
            return;
        };
        let number = view.number;
        let Some((what, job)) = self.pr_drafts.edit(number).start(act, details) else {
            return;
        };
        // What says something on the pull request is made where it's sent: finding its login can
        // run a credential helper, which mustn't hold the window up.
        let (repo, details) = (self.path.clone(), details.clone());
        // Lost before it was sent, it failed: the draft is let go of and says why.
        let lost = Box::new(hosting.clone());
        let failed = move |error| Msg::PrPosted {
            hosting: lost,
            number,
            what,
            result: Err(error),
        };
        spawn_or(&self.forge_sender(), ctx, failed, move || Msg::PrPosted {
            hosting: Box::new(hosting.clone()),
            number,
            what,
            result: match pages.target(&repo, &hosting, &details) {
                Some(target) => job(target.as_ref()),
                None => {
                    Err(crate::i18n::text("repo-workflows-pr_review-pr-send-73ed2a2f").to_owned())
                }
            },
        });
    }

    pub(in crate::repo) fn pr_posted(
        &mut self,
        number: u64,
        what: Posted,
        result: Result<(), String>,
        ctx: &egui::Context,
    ) {
        let Some(outcome) = self.pr_drafts.edit(number).posted(what, result) else {
            return;
        };
        self.toast(crate::repo::Notice::plain(outcome));
        // Until the page shows the new state, anything sent would go by the old one.
        if self.pr_view.as_ref().is_some_and(|v| v.number == number) {
            self.pr_drafts.edit(number).posting = true;
            self.load_pr(ctx);
            let read = Some(self.pr_focus.read());
            if let Some(draft) = self.pr_drafts.started(number) {
                draft.settling = read;
            }
        }
        if what == Posted::Merge {
            if let Some(draft) = self.pr_drafts.started(number) {
                draft.confirm_merge = false;
            }
            // The list of open pull requests has changed, and so has the base branch.
            self.load_prs(ctx);
            self.apply(Action::Fetch, ctx);
        }
    }
}

/// What `act` sends from `draft`, and how: `None` for what sends nothing.
fn post_job(act: PrAct, draft: &PrDraft, details: &PrDetails) -> Option<(Posted, PostJob)> {
    let line = draft.target.clone().map(|t| LineComment {
        path: t.path,
        line: t.line,
        side: t.side,
        body: draft.line_text.clone(),
    });
    let sent: (Posted, PostJob) = match act {
        PrAct::PostComment => {
            let body = draft.comment.clone();
            (Posted::Comment, Box::new(move |t| t.comment(&body)))
        }
        PrAct::Submit(verdict) => {
            let body = draft.review.clone();
            (
                Posted::Review(verdict),
                Box::new(move |t| t.review(verdict, &body)),
            )
        }
        PrAct::AddPending => {
            let line = line?;
            (Posted::AddPending, Box::new(move |t| t.add_pending(&line)))
        }
        PrAct::PostLineNow => {
            let line = line?;
            (Posted::LineNow, Box::new(move |t| t.comment_now(&line)))
        }
        PrAct::RemovePending(comment) => {
            // The whole review goes with its last comment, but only when all of them were read: a
            // thread may hold more than came with the page.
            let last = details.extras.pending_comments().count() <= 1
                && !details.extras.threads.iter().any(|t| t.more_comments);
            (
                Posted::RemovePending,
                Box::new(move |t| t.remove_pending(&comment, last)),
            )
        }
        PrAct::DiscardPending => (Posted::Discard, Box::new(|t| t.discard_pending())),
        PrAct::Reply(thread) => {
            let body = draft.line_text.clone();
            let pending = details.extras.pending_review.is_some();
            (
                Posted::Reply { pending },
                Box::new(move |t| t.reply(&thread, &body)),
            )
        }
        PrAct::ReplyConversation(thread) => {
            let body = draft.comment.clone();
            (Posted::Comment, Box::new(move |t| t.reply(&thread, &body)))
        }
        PrAct::SetResolved(thread, resolved) => (
            Posted::Resolve(resolved),
            Box::new(move |t| t.set_resolved(&thread, resolved)),
        ),
        PrAct::ApplySuggestion { thread, suggestion } => {
            // Where the forge can't resolve the thread, applying the change is all there is.
            let resolve = details
                .extras
                .threads
                .iter()
                .any(|t| t.id == thread && t.can_resolve);
            (
                Posted::Suggestion,
                Box::new(move |t| {
                    t.apply_suggestion(&suggestion)?;
                    if resolve {
                        t.set_resolved(&thread, true).map_err(|e| {
                            crate::i18n::message(
                                "repo-workflows-pr_review-post-job-76c33b59",
                                &[("e", (e).clone().into())],
                            )
                        })?;
                    }
                    Ok(())
                }),
            )
        }
        PrAct::Dismiss => {
            let review = draft.dismissing.clone()?;
            let message = draft.dismiss_text.clone();
            (
                Posted::Dismiss,
                Box::new(move |t| t.dismiss(&review, &message)),
            )
        }
        PrAct::Merge => {
            let method = draft.merge_method.unwrap_or_default();
            // The repository as the forge names it, as the merge box compares it.
            let own_repo = crate::pull_request::repo_of_url(&details.url).map(|(_, path)| path);
            let delete = crate::repo::pr_merge::deletes_branch(
                own_repo.is_some() && details.extras.head_repo.as_deref() == own_repo.as_deref(),
                details.extras.delete_branch_on_merge,
                draft.delete_branch,
            );
            (Posted::Merge, Box::new(move |t| t.merge(method, delete)))
        }
        _ => return None,
    };
    Some(sent)
}
