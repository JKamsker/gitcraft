//! What becomes of the answers the review gets, those of two versions never mixed.

use egui::Context;

use super::work::{Answer, Ask, LONGEST_LIMIT, Reply, now};
use super::{CloneFreeReview, Version, no_files};
use crate::forge::clone_free::{FilesPage, ReadError};
use crate::pull_request::{self as pr, PrDetails};

impl CloneFreeReview {
    pub(super) fn take(&mut self, ask: Ask, reply: Reply, ctx: &Context) {
        if let Err(ReadError::RateLimited {
            retry_at: Some(retry_at),
        }) = &reply
        {
            self.limited(&ask, *retry_at);
        }
        match reply {
            Ok(Answer::Overview(details, repository)) => {
                self.overview_arrived(*details, repository, ctx);
            }
            Ok(Answer::Conversation(details, threads)) => {
                if let Some(ReadError::RateLimited {
                    retry_at: Some(retry_at),
                }) = &threads
                {
                    self.limited(&Ask::Conversation, *retry_at);
                }
                self.conversation_arrived(*details, threads);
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
                if let Ask::Content(path, side) | Ask::Colours(path, side) = ask {
                    self.contents.put((path, side), Ok(text));
                }
            }
            Err(error) => match ask {
                Ask::Overview => self.error = Some(error),
                Ask::Conversation => self.talk_error = Some(error),
                Ask::Files(_) => self.files_error = Some(error),
                Ask::Patch(path) => self.drawn.put(path, Err(error)),
                Ask::Content(path, side) | Ask::Colours(path, side) => {
                    self.contents.put((path, side), Err(error))
                }
            },
        }
    }

    fn limited(&mut self, ask: &Ask, retry_at: u64) {
        *self.limits.of(ask) = Some(retry_at.min(now() + LONGEST_LIMIT));
    }

    fn overview_arrived(&mut self, details: PrDetails, repository: String, ctx: &Context) {
        let before = std::mem::replace(&mut self.source.hosting.path, repository);
        if before != self.source.hosting.path {
            self.renamed.get_or_insert(before);
        }
        let version = Some(Version {
            base_branch: details.base_branch.clone(),
            base: details.base_oid.clone(),
            head: details.head_oid.clone(),
        });
        let restored = self.draft.line_head.take();
        let before = self.version.as_ref();
        if before
            .is_some_and(|v| (&v.head, &v.base_branch) != (&details.head_oid, &details.base_branch))
            || restored.is_some_and(|head| head != details.head_oid || self.draft.on_old_side())
        {
            // The number of the line picked may be another line's now. What the old side is
            // depends on the base branch too, which isn't kept with a line.
            self.draft.head_moved();
        }
        if self.version == version {
            self.pending.retain(|p| p.ask != Ask::Conversation);
            // What failed is asked for again too, once it is looked at.
            self.drawn.retain(Result::is_ok);
            self.contents.retain(Result::is_ok);
            // What was said on it stays until it was read again too.
            let shown = self.details.take().unwrap_or_default();
            self.show_details(PrDetails {
                title: details.title,
                body: details.body,
                state: details.state,
                draft: details.draft,
                updated_at: details.updated_at,
                labels: details.labels,
                ..shown
            });
        } else {
            // Asked for since, with the commits of the version before.
            self.pending.clear();
            self.version = version;
            self.files = no_files(details.head_oid.clone());
            self.patches.clear();
            self.next = Some(1);
            self.drawn.clear();
            self.contents.clear();
            self.talk = false;
            self.show_details(details);
        }
        self.talk_error = None;
        self.files_error = None;
        if self.next == Some(1) {
            self.more_files(ctx);
        }
        self.ask(Ask::Conversation, ctx);
    }

    /// `threads`: why those on lines aren't in `details`.
    fn conversation_arrived(&mut self, details: PrDetails, threads: Option<ReadError>) {
        let Some(version) = &self.version else {
            return;
        };
        // Proposed to another branch meanwhile: the files listed aren't those any more.
        if details.base_branch != version.base_branch {
            self.talk_error = Some(ReadError::Moved);
            return;
        }
        let known = self.talk;
        self.talk = true;
        self.talk_error = threads;
        if known && self.talk_error.is_some() {
            // Those read before are worth more than the rest being newer.
            return;
        }
        self.stale = false;
        self.show_details(details);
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
        // A review is dismissed by those who maintain the repository, and they have a clone.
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
