//! The open pull (or merge) requests of the repository's forge as the tab has them (#194):
//! the list shown, a newer one waiting for the user to be done with it, when the forge was
//! asked last and what went wrong. Everyone reads the list shown as a slice; it changes only
//! through the transitions here, so rows never move under the pointer and an answer to an
//! older question is never taken.

use std::path::Path;
use std::time::Instant;

use crate::forge::{Hosting, PullRequest};
use crate::repo::{Action, RepoTab};

/// How long (in seconds) after the list was last in use a newer one waits before it replaces it.
const IN_USE_GRACE: f64 = 3.0;

/// Where the time the tab's list was last in use is kept (egui's clock).
fn in_use_id(tab: &Path) -> egui::Id {
    egui::Id::new(("pr-list-in-use", tab))
}

/// Where the last list read is kept, per repository, hosting and account (a profile's), across
/// restarts.
fn cache_id(repo: &Path, hosting: &Hosting) -> egui::Id {
    let account = crate::connections::current();
    egui::Id::new((
        "pr-list-cache",
        repo,
        &hosting.host,
        &hosting.path,
        &account.git_config,
        &account.choices,
    ))
}

/// Whether a list read anew replaces the `shown` one now: when nothing would move, or the list
/// was last in use `since` seconds ago, long enough (`None`: not at all).
fn apply_now(shown: &[PullRequest], fresh: &[PullRequest], since: Option<f64>) -> bool {
    shown == fresh || shown.is_empty() || since.is_none_or(|since| since >= IN_USE_GRACE)
}

#[derive(Default)]
pub(in crate::repo) struct PrList {
    shown: Vec<PullRequest>,
    /// Whether the list shown came from persistence rather than a fresh forge response.
    from_cache: bool,
    /// A newer list, read while the pointer was on the shown one: it waits until the user is
    /// done there, or brings it in from the header (see `sidebar::pull_requests`).
    waiting: Option<Vec<PullRequest>>,
    error: Option<String>,
    /// When the forge was asked last: only the answer to that question is taken.
    asked: Option<Instant>,
}

impl std::ops::Deref for PrList {
    type Target = [PullRequest];

    fn deref(&self) -> &[PullRequest] {
        &self.shown
    }
}

impl PrList {
    pub(in crate::repo) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(in crate::repo) fn last_asked(&self) -> Option<Instant> {
        self.asked
    }

    pub(in crate::repo) fn newer_waits(&self) -> bool {
        self.waiting.is_some()
    }

    /// The list shown is what the forge answered last, so its commits can be trusted.
    pub(in crate::repo) fn is_fresh(&self) -> bool {
        !self.from_cache && self.waiting.is_none()
    }

    /// The forge is asked now: answers to earlier questions count no more.
    pub(in crate::repo) fn ask(&mut self) -> Instant {
        let now = Instant::now();
        self.asked = Some(now);
        now
    }

    pub(in crate::repo) fn failed(&mut self, error: String) {
        self.error = Some(error);
    }

    /// Another account is signed in: nothing read before is its to see.
    pub(in crate::repo) fn account_changed(&mut self) {
        *self = Self {
            asked: Some(Instant::now()),
            ..Self::default()
        };
    }

    /// The tab follows another forge remote. The same repository's list stays shown until it
    /// is read again; another's (`moved`) goes at once.
    pub(in crate::repo) fn forge_changed(&mut self, moved: bool) {
        if moved {
            self.shown.clear();
        }
        self.waiting = None;
        self.error = None;
        self.asked = None;
    }

    fn take(&mut self, prs: Vec<PullRequest>) {
        self.waiting = None;
        self.shown = prs;
        self.from_cache = false;
    }
}

#[cfg(test)]
impl PrList {
    pub(in crate::repo) fn show(&mut self, prs: Vec<PullRequest>) {
        self.shown = prs;
    }

    pub(in crate::repo) fn asked_at(&mut self, at: Instant) {
        self.asked = Some(at);
    }
}

impl RepoTab {
    /// The question asked last counts no more: a reload asks again when it is done.
    pub(in crate::repo) fn retire_pr_list(&mut self) {
        self.prs.asked = None;
    }

    /// Another view of the same repository starts with the list `from` shows, until it reads
    /// its own. A list not fresh there isn't here either.
    pub(in crate::repo) fn borrow_pr_list(&mut self, from: &Self) {
        self.prs.shown.clone_from(&from.prs.shown);
        self.prs.from_cache = !from.prs.is_fresh();
    }

    /// Notes when the list was last in use (the pointer on it, a row's menu open). A newer list
    /// waiting is let in once it has been left alone for [`IN_USE_GRACE`].
    pub(in crate::repo) fn note_pr_list_use(
        &self,
        ctx: &egui::Context,
        in_use: bool,
        acts: &mut Vec<Action>,
    ) {
        let id = in_use_id(&self.path);
        let now = ctx.input(|i| i.time);
        if in_use {
            ctx.data_mut(|d| d.insert_temp(id, now));
            return;
        }
        if !self.prs.newer_waits() {
            return;
        }
        let since = ctx.data(|d| d.get_temp::<f64>(id)).map(|at| now - at);
        match since {
            Some(since) if since < IN_USE_GRACE => {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(IN_USE_GRACE - since))
            }
            _ => acts.push(Action::ApplyPendingPrs),
        }
    }

    /// Takes in a list read anew: at once, unless it would move the rows under the user, who
    /// then gets it from the header (orange, with a refresh button) or once done with the list.
    pub(in crate::repo) fn prs_arrived(&mut self, prs: Vec<PullRequest>, ctx: &egui::Context) {
        self.prs.error = None;
        if let Some(hosting) = &self.hosting {
            let id = cache_id(self.repo_key(), hosting);
            ctx.data_mut(|d| d.insert_persisted(id, prs.clone()));
        }
        let since = ctx
            .data(|d| d.get_temp::<f64>(in_use_id(&self.path)))
            .map(|at| ctx.input(|i| i.time) - at);
        if apply_now(&self.prs, &prs, since) {
            self.take_prs(prs, ctx);
        } else {
            self.prs.waiting = Some(prs);
            ctx.request_repaint();
        }
    }

    /// Shows the list read while the shown one was in use.
    pub(in crate::repo) fn apply_pending_prs(&mut self, ctx: &egui::Context) {
        if let Some(prs) = self.prs.waiting.take() {
            self.take_prs(prs, ctx);
        }
    }

    fn take_prs(&mut self, prs: Vec<PullRequest>, ctx: &egui::Context) {
        self.prs.take(prs);
        if crate::network::background_may_run() {
            self.refresh_ci(ctx);
        }
        self.load_seen_heads(ctx);
    }

    /// Before the forge is asked, the list it gave last time for `hosting` (kept across
    /// restarts), so that the section isn't empty meanwhile.
    pub(in crate::repo) fn seed_prs(&mut self, hosting: &Hosting, ctx: &egui::Context) {
        if !self.prs.is_empty() || self.prs.newer_waits() {
            return;
        }
        let id = cache_id(self.repo_key(), hosting);
        if let Some(prs) = ctx.data_mut(|d| d.get_persisted::<Vec<PullRequest>>(id)) {
            self.prs.shown = prs;
            self.prs.from_cache = true;
        }
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
