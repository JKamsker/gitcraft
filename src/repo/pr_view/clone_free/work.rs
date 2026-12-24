//! What the review asks of the forge, in the background, and what becomes of the answers. Each
//! question has a channel and a cancellation of its own: dropping it withdraws the question, so
//! an answer nobody waits for any more has nowhere to arrive.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::Context;

use super::{CloneFreeReview, Pane, no_files, path_on};
use crate::forge::clone_free::{FilesPage, ReadError};
use crate::pull_request::{self as pr, DiffSide, PrDetails};
use crate::repo::diff::{self, DiffData};
use crate::repo::file_text::FileText;
use crate::theme::Tokens;

/// The longest a rate limit is taken to last: GitHub's are by the hour, and the clock here may
/// be behind the server's.
const LONGEST_LIMIT: u64 = 61 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Overview,
    Conversation,
    Files(u32),
    /// Not asked of the forge: the patch is here, and made ready to draw.
    Patch(String),
    Content(String, DiffSide),
}

pub(super) enum Answer {
    Overview(Box<PrDetails>, String),
    Conversation(Box<PrDetails>),
    Files(FilesPage),
    Patch(Box<DiffData>),
    /// The file, and the merge base if it was needed.
    Content(FileText, Option<String>),
}

type Reply = Result<Answer, ReadError>;

pub(super) struct Pending {
    pub(super) ask: Ask,
    reply: Receiver<Reply>,
    /// Dropped with this, it cancels the work.
    _scope: crate::tasks::Scope,
}

/// Until when GitHub takes no more requests, of its two kinds.
#[derive(Default)]
pub(super) struct Limits {
    rest: Option<u64>,
    graphql: Option<u64>,
}

impl Limits {
    fn of(&mut self, ask: &Ask) -> &mut Option<u64> {
        match ask {
            Ask::Conversation => &mut self.graphql,
            _ => &mut self.rest,
        }
    }
}

fn now() -> u64 {
    u64::try_from(crate::git::now()).unwrap_or(0)
}

impl CloneFreeReview {
    /// Reads the pull request (again). What is shown stays until the answer is there.
    pub(super) fn reload(&mut self, ctx: &Context) {
        self.pending.clear();
        self.error = None;
        self.ask(Ask::Overview, ctx);
    }

    pub(super) fn waits(&self, wanted: impl Fn(&Ask) -> bool) -> bool {
        self.pending.iter().any(|pending| wanted(&pending.ask))
    }

    /// Takes in the answers that came, and asks for what is shown and not here yet.
    pub(super) fn update(&mut self, ctx: &Context) {
        if !self.source.valid() {
            // Another account may not see what the last one did.
            let source = self.source.renewed();
            *self = Self::new(source);
        }
        let dark = Tokens::get(ctx).dark;
        if self.dark != dark {
            self.dark = dark;
            self.drawn.clear();
            self.contents.clear();
            self.pending
                .retain(|p| !matches!(p.ask, Ask::Patch(_) | Ask::Content(..)));
        }
        if self.details.is_none() && self.error.is_none() && !self.waits(|a| *a == Ask::Overview) {
            self.ask(Ask::Overview, ctx);
        }
        let mut at = 0;
        while let Some(pending) = self.pending.get(at) {
            let reply = match pending.reply.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => {
                    at += 1;
                    continue;
                }
                // The work ended without an answer.
                Err(TryRecvError::Disconnected) => Err(ReadError::Cancelled),
            };
            let ask = self.pending.remove(at).ask;
            self.take(ask, reply, ctx);
        }
        self.want_file(ctx);
    }

    /// Asks for what the file open needs, once.
    fn want_file(&mut self, ctx: &Context) {
        let Some(open) = self.open.clone() else {
            return;
        };
        let Some(file) = self.opened() else {
            // On a page further on.
            if self.files_error.is_none() && self.details.is_some() {
                self.more_files(ctx);
            }
            return;
        };
        let ask = match self.pane {
            Pane::Changes => (self.patches.contains_key(&open) && self.drawn.get(&open).is_none())
                .then_some(Ask::Patch(open)),
            Pane::Whole(side) => path_on(file, side)
                .map(|path| (path.to_owned(), side))
                .filter(|key| self.contents.get(key).is_none())
                .map(|(path, side)| Ask::Content(path, side)),
        };
        if let Some(ask) = ask
            && !self.waits(|pending| *pending == ask)
        {
            // Those of files passed over on the way here aren't needed any more.
            self.pending
                .retain(|p| !matches!(p.ask, Ask::Patch(_) | Ask::Content(..)));
            self.ask(ask, ctx);
        }
    }

    /// Asks for the next page of files, if there is one.
    pub(super) fn more_files(&mut self, ctx: &Context) {
        if let Some(page) = self.next
            && !self.waits(|ask| matches!(ask, Ask::Files(_)))
        {
            self.files_error = None;
            self.ask(Ask::Files(page), ctx);
        }
    }

    pub(super) fn ask(&mut self, ask: Ask, ctx: &Context) {
        let remote = !matches!(ask, Ask::Patch(_));
        let limit = self.limits.of(&ask);
        if remote && let Some(retry_at) = limit.filter(|&at| at > now()) {
            let refused = Err(ReadError::RateLimited {
                retry_at: Some(retry_at),
            });
            self.take(ask, refused, ctx);
            return;
        }
        let Some(work) = self.work(&ask) else {
            return;
        };
        let (tx, reply) = channel();
        let scope = crate::tasks::Scope::default();
        let repaint = ctx.clone();
        let job = Box::new(move || {
            let _ = tx.send(work());
            repaint.request_repaint();
        });
        match submit(&scope, job) {
            Ok(()) => self.pending.push(Pending {
                ask,
                reply,
                _scope: scope,
            }),
            Err(error) => self.take(ask, Err(ReadError::Other(error)), ctx),
        }
    }

    /// The work behind `ask`; `None` if there is nothing it could be about.
    fn work(&self, ask: &Ask) -> Option<Box<dyn FnOnce() -> Reply + Send>> {
        let source = self.source.clone();
        let commits = self
            .details
            .as_ref()
            .map(|d| (d.base_oid.clone(), d.head_oid.clone()));
        Some(match ask.clone() {
            Ask::Overview => Box::new(move || {
                let (details, repository) = source.overview()?;
                Ok(Answer::Overview(Box::new(details), repository))
            }),
            Ask::Conversation => {
                let (_, head) = commits?;
                Box::new(move || {
                    let details = source.conversation(&head)?;
                    Ok(Answer::Conversation(Box::new(details)))
                })
            }
            Ask::Files(page) => {
                let (_, head) = commits?;
                Box::new(move || source.files(&head, page).map(Answer::Files))
            }
            Ask::Patch(path) => {
                let (patch, dark) = (self.patches.get(&path)?.clone(), self.dark);
                Box::new(move || {
                    let data = diff::forge_patch(&path, &patch, dark);
                    Ok(Answer::Patch(Box::new(data)))
                })
            }
            Ask::Content(path, side) => {
                let ((base, head), dark) = (commits?, self.dark);
                let known = Some(self.files.from.clone()).filter(|from| !from.is_empty());
                Box::new(move || {
                    let from = match (side, known) {
                        (DiffSide::Right, known) => known,
                        (DiffSide::Left, Some(known)) => Some(known),
                        (DiffSide::Left, None) => Some(source.merge_base(&base, &head)?),
                    };
                    let commit = match side {
                        DiffSide::Left => from.as_deref().unwrap_or(&base),
                        DiffSide::Right => &head,
                    };
                    let bytes = source.file(commit, &path)?;
                    Ok(Answer::Content(FileText::new(&bytes, &path, dark), from))
                })
            }
        })
    }

    fn take(&mut self, ask: Ask, reply: Reply, ctx: &Context) {
        if let Err(ReadError::RateLimited {
            retry_at: Some(retry_at),
        }) = &reply
        {
            *self.limits.of(&ask) = Some((*retry_at).min(now() + LONGEST_LIMIT));
        }
        match reply {
            Ok(Answer::Overview(details, repository)) => {
                self.overview_arrived(*details, repository, ctx);
            }
            Ok(Answer::Conversation(details)) => {
                self.talk = Some(Ok(()));
                self.show_details(*details);
            }
            Ok(Answer::Files(page)) => self.files_arrived(page),
            Ok(Answer::Patch(data)) => {
                if let Ask::Patch(path) = ask {
                    self.drawn.put(path, Ok(*data));
                }
            }
            Ok(Answer::Content(text, from)) => {
                if let Some(from) = from {
                    self.files.from = from;
                }
                if let Ask::Content(path, side) = ask {
                    self.contents.put((path, side), Ok(text));
                }
            }
            Err(error) => match ask {
                Ask::Overview => self.error = Some(error),
                Ask::Conversation => self.talk = Some(Err(error)),
                Ask::Files(_) => self.files_error = Some(error),
                Ask::Patch(path) => self.drawn.put(path, Err(error)),
                Ask::Content(path, side) => self.contents.put((path, side), Err(error)),
            },
        }
    }

    fn overview_arrived(&mut self, details: PrDetails, repository: String, ctx: &Context) {
        self.source.hosting.path = repository;
        let same = self.details.as_ref().is_some_and(|shown| {
            shown.head_oid == details.head_oid && shown.base_oid == details.base_oid
        });
        if same {
            // What was said on it stays until it was read again too.
            let shown = self.details.take().unwrap_or_default();
            self.show_details(PrDetails {
                title: details.title,
                body: details.body,
                state: details.state,
                draft: details.draft,
                base_branch: details.base_branch,
                updated_at: details.updated_at,
                labels: details.labels,
                ..shown
            });
        } else {
            self.files = no_files(details.head_oid.clone());
            self.patches.clear();
            self.next = Some(1);
            self.drawn.clear();
            self.contents.clear();
            self.talk = None;
            self.show_details(details);
        }
        self.files_error = None;
        if self.next == Some(1) {
            self.more_files(ctx);
        }
        self.ask(Ask::Conversation, ctx);
    }

    fn files_arrived(&mut self, page: FilesPage) {
        self.next = page.next;
        for file in page.files {
            if let Some(patch) = file.patch {
                self.patches.insert(file.file.path.clone(), patch);
            }
            self.files.files.push(file.file);
        }
    }

    /// Takes `details` as what is shown, its texts made safe.
    fn show_details(&mut self, mut details: PrDetails) {
        // The checks open in the browser: the view of a pipeline is one of a repository's tab.
        details.forge = None;
        // Nothing is written from here, so no review is offered to be dismissed.
        for entry in &mut details.timeline {
            entry.review_id = None;
        }
        let host = self.source.hosting.host.clone();
        let prepare = |text: &str| pr::safe_blocks(text, &host);
        self.body = prepare(&details.body);
        self.entries = details.timeline.iter().map(|e| prepare(&e.body)).collect();
        self.thread_bodies = details
            .extras
            .threads
            .iter()
            .flat_map(|thread| &thread.comments)
            .map(|comment| (comment.id.clone(), prepare(&comment.body)))
            .collect();
        self.details = Some(details);
    }
}

type Job = Box<dyn FnOnce() + Send>;

#[cfg(not(test))]
fn submit(scope: &crate::tasks::Scope, job: Job) -> Result<(), String> {
    crate::tasks::pool()?
        .submit(
            scope.0.clone(),
            crate::tasks::Priority::Interactive,
            None,
            job,
        )
        .map_err(str::to_owned)
}

#[cfg(test)]
thread_local! {
    /// The work asked for on this test's thread, which runs it itself: its `gh` stands in for
    /// the real one there only.
    static HELD: std::cell::RefCell<Vec<(crate::tasks::Cancellation, Job)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn submit(scope: &crate::tasks::Scope, job: Job) -> Result<(), String> {
    HELD.with(|held| held.borrow_mut().push((scope.0.clone(), job)));
    Ok(())
}

/// Does the work asked for so far that wasn't withdrawn; returns how much of it there was.
#[cfg(test)]
pub(crate) fn run_held() -> usize {
    let held = HELD.with(|held| std::mem::take(&mut *held.borrow_mut()));
    held.into_iter()
        .filter(|(cancel, _)| !cancel.is_cancelled())
        .map(|(cancel, job)| crate::tasks::with_cancellation(cancel, job))
        .count()
}
