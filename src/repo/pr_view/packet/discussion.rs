//! What has been said on a pull request, as the packet takes it: a comment or review, or a
//! whole thread on a line. Comments of a pending review never are: nobody but the person
//! logged in has seen them.

use crate::pr_threads::{Thread, ThreadComment};
use crate::pull_request::{Entry, EntryKind, PrDetails};

#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    Entry(&'a Entry),
    Thread(&'a Thread),
}

/// Everything said that a packet can hold: the conversation, then the threads.
pub(super) fn items(details: &PrDetails) -> impl Iterator<Item = Item<'_>> {
    let said = details
        .timeline
        .iter()
        // Those on lines are in the threads.
        .filter(|entry| !matches!(entry.kind, EntryKind::Inline { .. }))
        .map(Item::Entry);
    let threads = details
        .extras
        .threads
        .iter()
        // Azure's general comments are threads on no file, and in the conversation already.
        .filter(|thread| !thread.path.is_empty() && sent(thread).next().is_some())
        .map(Item::Thread);
    said.chain(threads)
}

/// The comments of `thread` others see too.
pub(super) fn sent(thread: &Thread) -> impl Iterator<Item = &ThreadComment> {
    thread.comments.iter().filter(|comment| !comment.pending)
}

impl<'a> Item<'a> {
    /// Names it for as long as it says the same, across readings of the pull request.
    pub fn key(self) -> String {
        match self {
            Item::Entry(e) => format!("entry\n{}\n{}\n{}\n{}", e.url, e.author, e.at, e.body),
            Item::Thread(thread) => format!("thread\n{}", thread.id),
        }
    }

    pub fn author(self) -> &'a str {
        match self {
            Item::Entry(entry) => &entry.author,
            Item::Thread(thread) => sent(thread).next().map_or("", |comment| &comment.author),
        }
    }

    pub fn texts(self) -> impl Iterator<Item = &'a str> {
        let (entry, thread) = match self {
            Item::Entry(entry) => (Some(entry), None),
            Item::Thread(thread) => (None, Some(thread)),
        };
        entry
            .map(|entry| entry.body.as_str())
            .into_iter()
            .chain(thread.into_iter().flat_map(sent).map(|c| c.body.as_str()))
    }

    /// All of it that a packet has: what was said, by whom and where.
    pub fn written(self) -> impl Iterator<Item = &'a str> {
        let (entry, thread) = match self {
            Item::Entry(entry) => (Some(entry), None),
            Item::Thread(thread) => (None, Some(thread)),
        };
        let around = entry
            .into_iter()
            .flat_map(|entry| [entry.author.as_str(), entry.url.as_str()]);
        let on_line = thread
            .into_iter()
            .flat_map(|t| std::iter::once(t.path.as_str()).chain(sent(t).map(|c| &*c.author)));
        self.texts().chain(around).chain(on_line)
    }

    pub fn resolved(self) -> bool {
        matches!(self, Item::Thread(thread) if thread.resolved)
    }

    /// Who said it and where, for the list to pick from.
    pub fn label(self) -> String {
        let author = self.author().to_owned();
        match self {
            Item::Entry(entry) => format!("{author} {}", verb(&entry.kind)),
            Item::Thread(thread) => format!("{author} · {}", place(thread)),
        }
    }
}

/// What the author of an entry did: "commented", "approved"…
pub(super) fn verb(kind: &EntryKind) -> &str {
    match kind {
        EntryKind::Comment | EntryKind::Inline { .. } => {
            crate::i18n::text("repo-workflows-r1-commented")
        }
        EntryKind::Review(verdict) => verdict,
    }
}

/// `src/a.rs:12`, or the file alone when the forge gives no line.
pub(super) fn place(thread: &Thread) -> String {
    match (thread.start_line, thread.line) {
        (Some(start), Some(line)) if start < line => format!("{}:{start}-{line}", thread.path),
        (_, Some(line)) => format!("{}:{line}", thread.path),
        _ => thread.path.clone(),
    }
}
