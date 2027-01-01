//! What the review asks of the forge, in the background; [`super::arrive`] takes in the answers.
//! Each question has a channel and a cancellation of its own: dropping it withdraws the question, so
//! an answer nobody waits for any more has nowhere to arrive.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::Context;

use super::{CloneFreeReview, Pane, path_on};
use crate::forge::clone_free::{FilesPage, ReadError};
use crate::pull_request::{DiffSide, PrDetails};
use crate::repo::diff::{self, DiffData};
use crate::repo::file_text::FileText;
use crate::theme::Tokens;

/// The longest a rate limit is taken to last: GitHub's are by the hour, and the clock here may
/// be behind the server's.
pub(super) const LONGEST_LIMIT: u64 = 61 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    Overview,
    Conversation,
    Files(u32),
    /// Not asked of the forge: the patch is here, and made ready to draw.
    Patch(String),
    Content(String, DiffSide),
    /// Not asked of the forge either: the file is here, in the colours of another theme.
    Colours(String, DiffSide),
}

impl Ask {
    fn is_of_file(&self) -> bool {
        matches!(self, Self::Patch(_) | Self::Content(..) | Self::Colours(..))
    }
}

pub(super) enum Answer {
    Overview(Box<PrDetails>, String),
    /// With why the threads on lines aren't in it, if so.
    Conversation(Box<PrDetails>, Option<ReadError>),
    Files(FilesPage),
    Patch(Box<DiffData>),
    /// The file, and the merge base if it was needed.
    Content(Whole, Option<String>),
}

/// A file as it was read, and as it is shown.
pub(super) struct Whole {
    pub(super) text: FileText,
    bytes: Arc<[u8]>,
    dark: bool,
}

impl Whole {
    fn new(bytes: Arc<[u8]>, path: &str, dark: bool) -> Self {
        let text = FileText::new(&bytes, path, dark);
        Self { text, bytes, dark }
    }
}

pub(super) type Reply = Result<Answer, ReadError>;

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
    pub(super) fn of(&mut self, ask: &Ask) -> &mut Option<u64> {
        match ask {
            Ask::Conversation => &mut self.graphql,
            _ => &mut self.rest,
        }
    }
}

pub(super) fn now() -> u64 {
    u64::try_from(crate::git::now()).unwrap_or(0)
}

impl CloneFreeReview {
    /// Reads the pull request (again). What is shown stays until the answer is there.
    pub(super) fn reload(&mut self, ctx: &Context) {
        self.pending.clear();
        self.error = None;
        self.ask(Ask::Overview, ctx);
    }

    /// F5: as the button does, not while something is on its way already.
    pub(crate) fn load_again(&mut self, ctx: &Context) {
        if self.pending.is_empty() {
            self.reload(ctx);
        }
    }

    pub(super) fn waits(&self, wanted: impl Fn(&Ask) -> bool) -> bool {
        self.pending.iter().any(|pending| wanted(&pending.ask))
    }

    /// Takes in the answers that came, and asks for what is shown and not here yet.
    pub(super) fn update(&mut self, ctx: &Context) {
        if !self.source.valid() {
            // Another account may not see what the last one did.
            let (id, renamed) = (self.id, self.renamed.take());
            // What was typed stays, as does a line picked if no commit came meanwhile.
            let mut draft = std::mem::take(&mut self.draft);
            let head = self.version.take().map(|version| version.head);
            draft.line_head = draft.line_head.or(head);
            *self = Self {
                id,
                renamed,
                draft,
                kept_as: std::mem::take(&mut self.kept_as),
                sending: self.sending.take(),
                notice: self.notice.take(),
                ..Self::new(self.source.renewed())
            };
        }
        let dark = Tokens::get(ctx).dark;
        if self.dark != dark {
            self.dark = dark;
            self.drawn.clear();
            // Whole files stay as they are until they are coloured anew.
            self.pending.retain(|p| !p.ask.is_of_file());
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
        self.take_sent(ctx);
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
            Pane::Whole(side) => path_on(file, side).and_then(|path| {
                let key = (path.to_owned(), side);
                match self.contents.get(&key) {
                    None => Some(Ask::Content(key.0, side)),
                    Some(Ok(whole)) if whole.dark != self.dark => Some(Ask::Colours(key.0, side)),
                    Some(_) => None,
                }
            }),
        };
        // Those of files passed over on the way here aren't needed any more, and would push out
        // others that are.
        self.pending
            .retain(|p| !p.ask.is_of_file() || Some(&p.ask) == ask.as_ref());
        if let Some(ask) = ask
            && !self.waits(|pending| *pending == ask)
        {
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
        let remote = !matches!(ask, Ask::Patch(_) | Ask::Colours(..));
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
        match submit(&scope.0, job) {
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
            .version
            .as_ref()
            .map(|version| (version.base.clone(), version.head.clone()));
        Some(match ask.clone() {
            Ask::Overview => Box::new(move || {
                let (details, repository) = source.overview()?;
                Ok(Answer::Overview(Box::new(details), repository))
            }),
            Ask::Conversation => {
                let (_, head) = commits?;
                Box::new(move || {
                    let (details, threads) = source.conversation(&head)?;
                    Ok(Answer::Conversation(Box::new(details), threads))
                })
            }
            Ask::Files(page) => {
                let version = self.version.clone()?;
                Box::new(move || {
                    // A list says nothing of the branch it is against, which may be another one
                    // since the pages before. That branch having moved on changes no file.
                    if page > 1 {
                        let (now, _) = source.overview()?;
                        if (now.base_branch, now.head_oid)
                            != (version.base_branch, version.head.clone())
                        {
                            return Err(ReadError::Moved);
                        }
                    }
                    source.files(&version.head, page).map(Answer::Files)
                })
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
                    let whole = Whole::new(bytes.into(), &path, dark);
                    Ok(Answer::Content(whole, from))
                })
            }
            Ask::Colours(path, side) => {
                let known = self.contents.get(&(path.clone(), side))?;
                let (bytes, dark) = (known.as_ref().ok()?.bytes.clone(), self.dark);
                Box::new(move || Ok(Answer::Content(Whole::new(bytes, &path, dark), None)))
            }
        })
    }
}

type Job = Box<dyn FnOnce() + Send>;

#[cfg(not(test))]
pub(super) fn submit(cancel: &crate::tasks::Cancellation, job: Job) -> Result<(), String> {
    crate::tasks::pool()?
        .submit(
            cancel.clone(),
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
pub(super) fn submit(cancel: &crate::tasks::Cancellation, job: Job) -> Result<(), String> {
    HELD.with(|held| held.borrow_mut().push((cancel.clone(), job)));
    Ok(())
}

/// Does the work asked for so far that wasn't withdrawn; returns how much of it there was.
#[cfg(all(test, unix))]
pub(super) fn run_held() -> usize {
    let held = HELD.with(|held| std::mem::take(&mut *held.borrow_mut()));
    held.into_iter()
        .filter(|(cancel, _)| !cancel.is_cancelled())
        .map(|(cancel, job)| crate::tasks::with_cancellation(cancel, job))
        .count()
}
