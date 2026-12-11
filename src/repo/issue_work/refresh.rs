//! Reading the issue of a branch again, one read at a time: only the read that is still
//! awaited lets the next one start, whether it answers, fails or is lost before it ran.

use super::link::{self, IssueLink};
use super::{IssueWork, RepoTab};
use crate::repo::{OpKind, Refresh};

impl IssueWork {
    /// A read of the issue of `branch` starts: from now on only its answer lets the next one
    /// start. Its request.
    fn refresh_started(&mut self, branch: String) -> u64 {
        self.refreshes += 1;
        self.refreshing = Some((branch, self.refreshes));
        self.refreshes
    }

    /// The read `request` answered: the next one may start, unless a newer one is awaited.
    fn refresh_ended(&mut self, request: u64) -> bool {
        let current = self.refreshing.as_ref().is_some_and(|(_, r)| *r == request);
        if current {
            self.refreshing = None;
        }
        current
    }

    /// The tab's channel was replaced (a suspend): what was asked of the issues never answers.
    pub(in crate::repo) fn answers_lost(&mut self) {
        self.refreshing = None;
        if let Some(picker) = self.picker.as_mut().filter(|p| p.waiting()) {
            picker.listed(Err(
                "The list was not read: the tab was suspended. Try again.".into(),
            ));
        }
    }
}

impl RepoTab {
    /// Reads the issue of `branch` again, in the background, and writes what is kept of it
    /// over what was.
    pub(super) fn refresh_issue(&mut self, branch: String, ctx: &egui::Context) {
        let hosting = self.hosting.clone();
        let Some(link) = self.issue_work.links.get(&branch).cloned() else {
            return;
        };
        if link.tracker.is_none() && !self.issue_matches_forge(&link) {
            self.status = Some(crate::repo::Notice::plain((
                "This issue belongs to another forge repository; open its saved URL to view it"
                    .into(),
                true,
            )));
            return;
        }
        let independent = link.tracker.is_some();
        let previous = link.clone();
        let connection = crate::connections::current();
        if self.issue_work.refreshing.is_some() {
            return;
        }
        let request = self.issue_work.refresh_started(branch.clone());
        let path = self.path.clone();
        #[cfg(test)]
        let recorded =
            super::tests::record_refresh(hosting.as_ref().filter(|_| !independent), link.number);
        self.issue_then(
            independent,
            ctx,
            Err,
            move || {
                #[cfg(test)]
                if let Some(issue) = recorded {
                    return Ok(issue);
                }
                match &link.tracker {
                    Some(identity) => crate::trackers::one(identity),
                    None => {
                        let hosting = hosting.ok_or_else(|| {
                            crate::i18n::text("repo-workflows-issue_work-refresh-issue-0c6fd7a6")
                                .to_owned()
                        })?;
                        hosting.forge.provider().issue(&path, &hosting, link.number)
                    }
                }
            },
            move |tab, result, ctx| {
                // Only the read still awaited goes on: an older one may answer after the
                // issues were dropped and read again.
                if !tab.issue_work.refresh_ended(request)
                    || connection != crate::connections::current()
                    || tab.issue_work.links.get(&branch) != Some(&previous)
                {
                    return;
                }
                let label = format!("Read {} again", previous.key());
                match result {
                    Ok(issue) => match &tab.busy_op {
                        Some(busy) => {
                            tab.status = Some(crate::repo::Notice::plain((
                                format!("{label}: wait for {busy}"),
                                true,
                            )));
                        }
                        None => {
                            let ops = link::write_ops(&branch, &IssueLink::of(&issue));
                            tab.run_ops(&label, ops, Refresh::All, OpKind::plain(), ctx);
                        }
                    },
                    Err(e) => {
                        tab.status = Some(crate::repo::Notice::plain((
                            format!("{label} failed: {e}"),
                            true,
                        )))
                    }
                }
            },
        );
    }
}
