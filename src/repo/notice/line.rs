//! The status line of a tab: the last thing it said (#194). Every feature has something to
//! say, so none of them owns what is there: they say it with the methods below. What is said
//! can be read as the `Option<Notice>` it is.

use super::Notice;
use crate::repo::RepoTab;

/// What the status line shows. Only the methods of [`RepoTab`] below put anything in it.
#[derive(Default)]
pub(in crate::repo) struct StatusLine(Option<Notice>);

impl std::ops::Deref for StatusLine {
    type Target = Option<Notice>;

    fn deref(&self) -> &Option<Notice> {
        &self.0
    }
}

impl std::fmt::Debug for StatusLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl RepoTab {
    /// Says `notice` in the status line, instead of what it said.
    pub(in crate::repo) fn say(&mut self, notice: Notice) {
        self.status.0 = Some(notice);
    }

    /// Empties the status line.
    pub(in crate::repo) fn say_nothing(&mut self) {
        self.status.0 = None;
    }

    /// Lets `edit` change the words the status line shows, if it shows any. What drew them in
    /// another form goes: it would still show the old words.
    pub(in crate::repo) fn reword_status(&mut self, edit: impl FnOnce(&mut String)) {
        if let Some((text, _)) = self.status.0.as_mut().map(Notice::edit_raw) {
            edit(text);
        }
    }

    /// Adds `more` to the words of the failure the status line shows. If it shows none, or
    /// something that went well, that stays as it is.
    pub(in crate::repo) fn extend_failure(&mut self, more: &str) {
        if self.status.as_deref().is_some_and(|(_, failed)| *failed) {
            self.reword_status(|text| text.push_str(more));
        }
    }

    /// [`Self::extend_failure`], with `why` on a line of its own.
    pub(in crate::repo) fn add_to_failure(&mut self, why: &str) {
        self.extend_failure(&format!("\n{why}"));
    }

    /// Refuses, saying so, a branch or commit name Git would read as an option: one from a
    /// remote or a pull request can be anything a ref name may be.
    pub(in crate::repo) fn refuses_option_like(&mut self, name: &str) -> bool {
        let bad = name.is_empty() || name.starts_with('-');
        if bad {
            self.say(Notice::plain((
                crate::i18n::message("repo-core-0369", &[("name", name.to_string().into())]),
                true,
            )));
        }
        bad
    }

    /// What the status line said, which is then empty.
    #[cfg(test)]
    pub(in crate::repo) fn take_status(&mut self) -> Option<Notice> {
        self.status.0.take()
    }
}

#[cfg(test)]
#[path = "line_tests.rs"]
mod tests;
