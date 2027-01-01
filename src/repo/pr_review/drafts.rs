//! What is typed on each pull request and not sent, by its number (#194): kept while other
//! pages show, saved across restarts, and dropped with the forge it was written for. The
//! review feature writes in a draft; everyone else asks what is there or in the way.

use std::collections::{BTreeMap, HashMap};

use super::{LineTarget, PrDraft};
use crate::drafts::{LineDraft, PrText};
use crate::pull_request::DiffSide;
use crate::repo::RepoTab;

#[derive(Default)]
pub(in crate::repo) struct PrDrafts {
    by_number: HashMap<u64, PrDraft>,
}

impl PrDrafts {
    pub(in crate::repo) fn of(&self, number: u64) -> Option<&PrDraft> {
        self.by_number.get(&number)
    }

    /// The draft of `number` to write in, started empty the first time.
    pub(in crate::repo) fn edit(&mut self, number: u64) -> &mut PrDraft {
        self.by_number.entry(number).or_default()
    }

    /// The draft of `number`, if one was started.
    pub(in crate::repo) fn started(&mut self, number: u64) -> Option<&mut PrDraft> {
        self.by_number.get_mut(&number)
    }

    /// Something is on its way to the forge, which must stay the one it is sent to.
    pub(in crate::repo) fn sending(&self) -> bool {
        self.by_number.values().any(PrDraft::sending)
    }

    pub(in crate::repo) fn has_text(&self) -> bool {
        self.by_number.values().any(PrDraft::has_text)
    }

    /// How many boxes have text in them, over all pull requests.
    pub(in crate::repo) fn boxes_with_text(&self) -> usize {
        self.by_number.values().map(PrDraft::boxes_with_text).sum()
    }

    /// What is kept across restarts, by number. `head`: the pull request shown and its latest
    /// commit, when its page is open.
    pub(in crate::repo) fn texts(&self, head: Option<(u64, &str)>) -> BTreeMap<u64, PrText> {
        self.by_number
            .iter()
            .filter_map(|(number, draft)| {
                // A line restored and not looked at since keeps the head it came with.
                let head = head
                    .filter(|(shown, _)| shown == number)
                    .map(|(_, head)| head)
                    .or(draft.line_head.as_deref());
                draft.text(head).map(|text| (*number, text))
            })
            .collect()
    }

    fn settle(&mut self, read: Option<u64>) {
        for draft in self.by_number.values_mut() {
            draft.settle(read);
        }
    }

    /// The tab follows another forge remote. Another repository (`moved`) has other pull
    /// requests. For the same one, completed posts were only waiting on reads that are
    /// invalidated now; pending ones have no `settling` and stay in the way.
    pub(in crate::repo) fn forge_changed(&mut self, moved: bool) {
        if moved {
            self.by_number.clear();
        } else {
            self.settle(None);
        }
    }
}

impl RepoTab {
    /// Puts back the texts kept for this repository's pull requests.
    pub(in crate::repo) fn restore_pr_texts(
        &mut self,
        texts: impl IntoIterator<Item = (u64, PrText)>,
    ) {
        for (number, text) in texts {
            self.pr_drafts.edit(number).restore(text);
        }
    }

    /// The read `request` has answered or failed: the posts waiting on it are done, whichever
    /// pull request is shown now.
    pub(in crate::repo) fn settle_pr_drafts(&mut self, request: Option<u64>) {
        self.pr_drafts.settle(request);
    }
}

impl PrDraft {
    /// Puts back what was typed in the last run.
    pub(in crate::repo) fn restore(&mut self, text: PrText) {
        self.comment = text.comment;
        self.review = text.review;
        self.line_text = text.line_text;
        if let Some(line) = text.line {
            self.target = Some(LineTarget {
                path: line.path,
                line: line.line,
                side: if line.new_side {
                    DiffSide::Right
                } else {
                    DiffSide::Left
                },
            });
            self.line_head = Some(line.head);
        }
    }

    /// Whether the line picked is one of the file as it was before.
    pub(in crate::repo) fn on_old_side(&self) -> bool {
        self.target
            .as_ref()
            .is_some_and(|target| target.side == DiffSide::Left)
    }

    /// How many boxes have text in them.
    pub(in crate::repo) fn boxes_with_text(&self) -> usize {
        [&self.comment, &self.review, &self.line_text]
            .iter()
            .filter(|text| !text.trim().is_empty())
            .count()
    }

    /// What is typed, if anything. `head` is the pull request's latest commit when its page is
    /// open: a line picked is kept only with it (it is let go of when the page is left).
    pub(in crate::repo) fn text(&self, head: Option<&str>) -> Option<PrText> {
        if self.boxes_with_text() == 0 {
            return None;
        }
        let line = self
            .target
            .as_ref()
            .zip(head)
            .filter(|_| !self.line_text.trim().is_empty())
            .map(|(target, head)| LineDraft {
                path: target.path.clone(),
                line: target.line,
                new_side: target.side == DiffSide::Right,
                head: head.to_owned(),
            });
        Some(PrText {
            comment: self.comment.clone(),
            review: self.review.clone(),
            line_text: self.line_text.clone(),
            line,
        })
    }
}

#[cfg(test)]
impl PrDrafts {
    pub(in crate::repo) fn insert(&mut self, number: u64, draft: PrDraft) {
        self.by_number.insert(number, draft);
    }

    pub(in crate::repo) fn is_empty(&self) -> bool {
        self.by_number.is_empty()
    }
}

/// `drafts[&7]`, for tests that know it is there.
#[cfg(test)]
impl std::ops::Index<&u64> for PrDrafts {
    type Output = PrDraft;

    fn index(&self, number: &u64) -> &PrDraft {
        &self.by_number[number]
    }
}
