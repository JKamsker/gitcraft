//! The row the tab goes to once the graph has it: a merge just put aside, or the changes of
//! one just brought back. The reload that shows it is waited for however long it takes.
use std::time::{Duration, Instant};

use super::graph;
use crate::repo::{Action, RepoTab, WIP_HASH};

/// How long the row is still looked for once the reload is in: a view that filters the
/// history adds its rows a little later, and one that hides the row never does.
const AFTER_READ: Duration = Duration::from_secs(10);

/// A row to show, and since when the tab has read what should have it.
pub(super) struct Reveal {
    row: Row,
    read: Option<Instant>,
}

enum Row {
    Parked(String),
    Changes,
}

impl Reveal {
    /// The row of the merge put aside as `id`. The caller reloads the tab right after.
    pub fn parked(id: &str) -> Self {
        Self {
            row: Row::Parked(id.to_owned()),
            read: None,
        }
    }

    /// The row of the uncommitted changes. The caller reloads the tab right after.
    pub fn changes() -> Self {
        Self {
            row: Row::Changes,
            read: None,
        }
    }
}

impl RepoTab {
    /// Another row was gone to: the one waited for doesn't take it away.
    pub(in crate::repo) fn resolver_forget_row(&mut self) {
        self.resolver.reveal = None;
    }

    /// The user goes to a place of their own choice. Not so the changes row while a merge is
    /// put aside: that row goes with the reload, and the merge's own takes its place.
    pub(in crate::repo) fn resolver_went_elsewhere(&mut self, action: &Action) {
        let changes = match action {
            Action::Select(row) => self.is_wip(*row),
            Action::FocusCommit => true,
            _ => false,
        };
        let parked = matches!(&self.resolver.reveal, Some(r) if matches!(r.row, Row::Parked(_)));
        if !(changes && parked) {
            self.resolver_forget_row();
        }
    }

    #[cfg(test)]
    pub(in crate::repo) fn resolver_wait_for_changes(&mut self) {
        self.resolver.reveal = Some(Reveal::changes());
    }

    #[cfg(test)]
    pub(in crate::repo) fn resolver_waits_for_row(&self) -> bool {
        self.resolver.reveal.is_some()
    }

    /// Selects and shows the row waited for, once the graph read after the change has it.
    pub(super) fn resolver_reveal(&mut self, ctx: &egui::Context) {
        if self.loading {
            return;
        }
        let Some(reveal) = &mut self.resolver.reveal else {
            return;
        };
        let since = *reveal.read.get_or_insert_with(Instant::now);
        let row = match &reveal.row {
            Row::Parked(id) => graph::parked_row_of(&self.commits, id),
            Row::Changes => self.commits.iter().position(|c| c.hash == WIP_HASH),
        };
        if let Some(row) = row {
            self.resolver.reveal = None;
            self.select(row, ctx);
            self.scroll_to = Some(row);
        } else if since.elapsed() > AFTER_READ {
            self.resolver.reveal = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixture::Repo;

    fn long_ago() -> Result<Instant, String> {
        Instant::now()
            .checked_sub(AFTER_READ * 2)
            .ok_or_else(|| "the clock just started".to_owned())
    }

    /// A tab whose graph has only the row of its uncommitted changes.
    fn tab(repo: &Repo, ctx: &egui::Context) -> RepoTab {
        let mut tab = RepoTab::new_deferred(repo.path().to_owned(), ctx);
        tab.loading = false;
        let changes = crate::git::Commit {
            hash: WIP_HASH.to_owned(),
            ..Default::default()
        };
        tab.commits = vec![std::sync::Arc::new(changes)];
        tab
    }

    #[test]
    fn the_row_is_waited_for_until_the_reload_is_in_however_long_that_takes() -> Result<(), String>
    {
        let repo = Repo::new("resolver reveal")?;
        let ctx = egui::Context::default();
        let mut tab = tab(&repo, &ctx);

        // The clock doesn't start while the reload runs.
        tab.loading = true;
        tab.resolver.reveal = Some(Reveal::changes());
        tab.resolver_reveal(&ctx);
        assert!(
            tab.resolver
                .reveal
                .as_ref()
                .is_some_and(|r| r.read.is_none())
        );
        assert_eq!(tab.selected, None);

        // In: the row is shown, whatever the clock says.
        tab.loading = false;
        tab.resolver.reveal = Some(Reveal {
            read: Some(long_ago()?),
            ..Reveal::changes()
        });
        tab.resolver_reveal(&ctx);
        assert!(tab.resolver.reveal.is_none());
        assert_eq!((tab.selected, tab.scroll_to), (Some(0), Some(0)));

        // The user chose a row while the reload ran: it stays theirs.
        tab.selected = None;
        tab.scroll_to = None;
        tab.resolver.reveal = Some(Reveal::changes());
        tab.apply(Action::Select(0), &ctx);
        assert!(tab.resolver.reveal.is_none());

        // The changes row goes once the merge is put aside: the merge's row is still shown.
        tab.resolver.reveal = Some(Reveal::parked("aside"));
        tab.apply(Action::Select(0), &ctx);
        tab.apply(Action::FocusCommit, &ctx);
        assert!(tab.resolver.reveal.is_some());
        tab.apply(Action::SelectStash(0), &ctx);
        assert!(tab.resolver.reveal.is_none());
        Ok(())
    }

    #[test]
    fn a_row_the_graph_never_gets_is_given_up_on_after_the_reload() -> Result<(), String> {
        let repo = Repo::new("resolver reveal never")?;
        let ctx = egui::Context::default();
        let mut tab = tab(&repo, &ctx);
        tab.resolver.reveal = Some(Reveal::parked("gone"));
        tab.resolver_reveal(&ctx);
        assert!(
            tab.resolver
                .reveal
                .as_ref()
                .is_some_and(|r| r.read.is_some())
        );
        tab.resolver.reveal = Some(Reveal {
            read: Some(long_ago()?),
            ..Reveal::parked("gone")
        });
        tab.resolver_reveal(&ctx);
        assert!(tab.resolver.reveal.is_none());
        assert_eq!(tab.selected, None);
        Ok(())
    }
}
