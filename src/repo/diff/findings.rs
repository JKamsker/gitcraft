//! SonarQube findings in the gutter of the diff (#203 slice 3), opt-in: a severity mark on each
//! line shown that a finding of the checked-out commit's analysis is placed on, with the finding's
//! rule, message, type and severity on hover, and a list of the file's findings that have no
//! such line, each with why. Which findings may be shown, and where they go, is decided by the
//! quality gate (`repo::quality_gate::overlay`, with `analysis::positions::place`); here it is
//! only shown. Findings are never shown for an analysis that isn't proven to be of the
//! commit checked out and of one of the commits the diff compares: the diff says why instead,
//! and shows no marks.

use std::collections::HashMap;
use std::sync::Arc;

use super::{DiffData, Kind};
use crate::analysis::findings::Finding;
use crate::analysis::positions::{Reason, Side};
use crate::repo::diff::DiffAct;
use crate::repo::file_view::FileViewAct;
use crate::repo::{Action, DiffKey, DiffView, RepoTab};
use crate::settings::Settings;

/// What the findings gutter is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FindingsAct {
    /// Show the marks in diffs, or stop (the setting).
    Toggle,
    /// Work out the marks of the diff shown.
    Load,
}

/// Why a finding of the diff's file has no mark on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Why {
    /// It is about the whole file.
    WholeFile,
    /// Placement found no line for it in this diff.
    Unplaced(Reason),
    /// Its line changed, but the diff doesn't show it as changed (whitespace changes hidden, a
    /// folded or partial diff).
    Hidden,
}

/// The findings of one diff and what they rest on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) struct Gutter {
    /// The analyzed commit (the commit checked out).
    pub(in crate::repo) analyzed: String,
    /// The bound SonarQube project, whose key may prefix the findings' paths.
    pub(in crate::repo) project: String,
    /// The side of the diff the analysis is of.
    pub(in crate::repo) side: Side,
    /// The findings about the diff's file, most severe first.
    pub(in crate::repo) findings: Vec<Finding>,
    /// By line shown (a removed line on the old side, an added or unchanged one on the new
    /// side): the findings on it, by index.
    pub(in crate::repo) lines: HashMap<(Side, u32), Vec<usize>>,
    /// The findings without a mark, and why.
    pub(in crate::repo) listed: Vec<(usize, Why)>,
}

impl Gutter {
    /// How many findings have a mark.
    pub(in crate::repo) fn marked(&self) -> usize {
        self.lines.values().map(Vec::len).sum()
    }
}

/// Why findings exist but are not shown on this diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Stale {
    /// The quality gate's analysis isn't proven to be of the commit checked out.
    Gate,
    /// A newer analysis landed while its findings were read.
    Changed,
    /// The analysis (of this commit) is of neither commit the diff compares.
    OtherCommit(String),
    /// The diff compares no commit (the index with the working tree).
    NoCommit,
}

/// What the overlay has for the diff shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Status {
    /// No SonarQube project is bound, or no connection is set up: nothing to show.
    Unavailable,
    /// The quality gate is being read.
    Checking,
    /// It couldn't be read: the failure's sentence.
    Failed(String),
    /// Findings, but not of this diff: no marks.
    Stale(Stale),
    Shown(Arc<Gutter>),
}

/// Numbers each placement, so only the latest one's answer is taken.
static TICKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The findings of the diff open: worked out again for every reading of the diff, every move
/// of HEAD and every new answer of the quality gate.
#[derive(Default)]
pub(in crate::repo) struct Overlay {
    /// The reading of the diff (`DiffView::data_request`) and HEAD it was worked out for.
    asked: Option<(u64, String)>,
    /// The source hash of the lines and HEAD the status shown is of.
    of: Option<(u64, String)>,
    /// The placement whose answer is awaited.
    ticket: u64,
    status: Option<Result<Status, String>>,
    /// The marks shown are the previous placement's (of the same lines and HEAD), kept until
    /// the new one is done.
    pending: bool,
}

impl Overlay {
    /// What is shown: `None` until the first answer.
    pub(in crate::repo) fn status(&self) -> Option<&Result<Status, String>> {
        self.status.as_ref()
    }

    pub(in crate::repo) fn pending(&self) -> bool {
        self.pending
    }

    fn gutter(&self) -> Option<&Gutter> {
        match &self.status {
            Some(Ok(Status::Shown(g))) => Some(g),
            _ => None,
        }
    }

    /// The findings on line `i` of the diff (most severe first), with the gutter they are of.
    pub(super) fn notes(&self, data: &DiffData, i: usize) -> Option<(&Gutter, &[usize])> {
        let gutter = self.gutter()?;
        let line = data.lines.get(i)?;
        let at = match line.kind {
            Kind::Add | Kind::Context => (Side::New, line.new?),
            Kind::Del => (Side::Old, line.old?),
            _ => return None,
        };
        let found = gutter.lines.get(&at)?;
        Some((gutter, found.as_slice()))
    }

    /// Forgets everything once the marks are off, so they are worked out afresh when turned
    /// on again, however that is done (the palette, the settings).
    pub(super) fn sync(&mut self, on: bool) {
        if !on && (self.asked.is_some() || self.status.is_some()) {
            *self = Self::default();
        }
    }

    /// Asks for the marks again (the quality gate's answer changed), keeping what is shown
    /// until then.
    pub(in crate::repo) fn forget(&mut self) {
        self.asked = None;
    }

    /// Whether nothing asks for the marks to be worked out again.
    #[cfg(test)]
    pub(in crate::repo) fn settled(&self) -> bool {
        self.asked.is_some()
    }

    /// Whether the overlay was worked out for `reading` of the diff at `head`.
    fn asked_for(&self, reading: u64, head: &str) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|(r, h)| *r == reading && h == head)
    }

    /// Settles `reading` of the diff (whose text hashes to `source`) at `head` with `status`,
    /// known at once; any placement still awaited is dropped.
    pub(in crate::repo) fn settle(
        &mut self,
        reading: u64,
        source: u64,
        head: &str,
        status: Status,
    ) {
        self.begin(reading, source, head);
        self.status = Some(Ok(status));
        self.pending = false;
    }

    /// Starts a placement for `reading` of the diff (whose text hashes to `source`) at `head`;
    /// returns its ticket. The marks shown so far are kept, pending, only while they are of
    /// the same lines at the same HEAD; otherwise nothing shows until the answer.
    pub(in crate::repo) fn begin(&mut self, reading: u64, source: u64, head: &str) -> u64 {
        let ticket = TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let of = (source, head.to_owned());
        let kept = self
            .status
            .take()
            .filter(|s| matches!(s, Ok(Status::Shown(_))) && self.of.as_ref() == Some(&of));
        *self = Self {
            asked: Some((reading, head.to_owned())),
            of: Some(of),
            ticket,
            pending: kept.is_some(),
            status: kept,
        };
        ticket
    }

    /// Takes the answer of placement `ticket`, unless a later one (or the toggle) replaced it.
    pub(in crate::repo) fn accept(&mut self, ticket: u64, answer: Result<Status, String>) {
        if self.ticket == ticket {
            self.status = Some(answer);
            self.pending = false;
        }
    }
}

/// The diffs findings can be placed on: not a merge's own resolution, not a conflict.
pub(super) fn applies(key: &DiffKey) -> bool {
    super::coverage::applies(key)
}

/// Asks for the marks when they are on and not worked out for this reading of the diff at
/// this HEAD yet.
pub(super) fn request(view: &DiffView, head: &str, on: bool, acts: &mut Vec<Action>) {
    if on
        && matches!(view.data, Some(Ok(_)))
        && applies(&view.key)
        && !view.findings.asked_for(view.data_request, head)
    {
        acts.push(Action::Diff(DiffAct::Findings(FindingsAct::Load)));
    }
}

/// Where a finding opens inside gitcraft: its file (a repository path, from the path
/// SonarQube reports for the bound `project`) as it is at the analyzed commit `revision`,
/// scrolled to its line and marking it. `None` for a finding about the project.
pub(in crate::repo) fn open_at(finding: &Finding, project: &str, revision: &str) -> Option<Action> {
    let path = crate::analysis::positions::normalize(finding.path.as_deref()?, project);
    let rev = Some(revision.to_owned()).filter(|r| !r.is_empty());
    Some(Action::FileView(match finding.line {
        Some(line) => FileViewAct::BlameAt {
            path,
            rev,
            line: usize::try_from(line).unwrap_or(1).max(1),
        },
        None => FileViewAct::Open {
            path,
            rev,
            tab: crate::repo::file_view::FileTab::File,
        },
    }))
}

impl RepoTab {
    /// Turns the findings marks on or off in every diff.
    pub(in crate::repo) fn toggle_diff_findings(&mut self, ctx: &egui::Context) {
        let mut settings = Settings::get(ctx);
        settings.diff_findings = !settings.diff_findings;
        settings.set(ctx);
        if let Some(view) = &mut self.diff {
            view.findings.sync(false);
        }
    }
}

#[cfg(test)]
#[path = "findings_tests.rs"]
mod tests;
