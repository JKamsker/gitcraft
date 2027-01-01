//! What the repository's own analyzers say of the diff shown (#173 item 17), opt-in: a mark on
//! each line shown that one annotated, their summaries, and what has no line here, each with
//! why. The analyzers, whether they may run and their runs are the review feature's
//! (`repo::quality_gate::external`, over `analysis::external`); here they are only shown. An
//! analyzer that wasn't run, or gave no report, is shown as that, never as finding nothing.

use std::collections::HashMap;
use std::sync::Arc;

use super::{DiffData, Kind};
use crate::analysis::external::config::File;
use crate::analysis::external::request::Comparison;
use crate::analysis::external::{Annotation, Failure, Report, Revisions, Side};
use crate::repo::diff::DiffAct;
use crate::repo::{Action, DiffKey, DiffView, RepoTab};
use crate::settings::Settings;

/// What the analyzers' annotations are asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AnnotationsAct {
    /// Show them in diffs, or stop (the setting).
    Toggle,
    /// Read which analyzers there are and what the diff shown compares.
    Load,
    /// Work out the marks of the lines shown.
    Place,
    /// Let the analyzers of the file with this digest run in this repository.
    Trust(String),
    /// Take that back.
    Distrust,
    /// Run the analyzers on what the diff shown compares.
    Run,
    Cancel,
}

/// Why an annotation has no mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Why {
    /// It is of this file, but none of its lines is shown.
    NotShown,
    /// It is of this file, whose lines aren't those shown: a program converted it (textconv).
    Converted,
    /// It is of another file.
    OtherFile,
}

/// How far an analyzer got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Progress {
    NotRun,
    /// Until fewer others run.
    Waiting,
    Running,
    Done(Arc<Report>),
    Failed(Failure),
}

/// The annotation `annotation` of the analyzer `analyzer`, by their indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::repo) struct Note {
    pub(in crate::repo) analyzer: usize,
    pub(in crate::repo) annotation: usize,
}

/// The analyzers and what they said of what the diff compares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) struct Shown {
    /// The commits compared; not known for uncommitted changes that weren't asked about.
    pub(in crate::repo) revisions: Option<Revisions>,
    /// The comparison, when it is of uncommitted changes.
    pub(in crate::repo) uncommitted: Option<Comparison>,
    /// The run is of uncommitted changes that are others by now: nothing it found is here.
    pub(in crate::repo) stale: bool,
    /// Whether they are is being looked at, and nothing it found is here until that is known.
    pub(in crate::repo) checking: bool,
    /// Why that couldn't be told.
    pub(in crate::repo) unchecked: Option<String>,
    /// Each one's name and how far it got, in the file's order.
    pub(in crate::repo) analyzers: Vec<(String, Progress)>,
    /// By line shown (a removed one by its old number, any other by its new one): the
    /// annotations on it, most severe first.
    pub(in crate::repo) lines: HashMap<(Side, u32), Vec<Note>>,
    /// Those without a mark, this file's first.
    pub(in crate::repo) listed: Vec<(Note, Why)>,
}

impl Shown {
    /// The annotation `note` names, and its analyzer's name.
    pub(in crate::repo) fn note(&self, note: Note) -> Option<(&str, &Annotation)> {
        let (name, progress) = self.analyzers.get(note.analyzer)?;
        match progress {
            Progress::Done(report) => Some((name, report.annotations.get(note.annotation)?)),
            _ => None,
        }
    }

    pub(in crate::repo) fn marked(&self) -> usize {
        self.lines.values().map(Vec::len).sum()
    }

    pub(super) fn active(&self) -> bool {
        self.analyzers
            .iter()
            .any(|(_, p)| matches!(p, Progress::Waiting | Progress::Running))
    }

    /// This until it is known whether the uncommitted changes are still those; `None` for
    /// commits, whose marks may be of other lines.
    fn unconfirmed(&self) -> Option<Self> {
        self.uncommitted.as_ref()?;
        Some(Self {
            checking: self.ran() && !self.stale,
            lines: HashMap::new(),
            listed: Vec::new(),
            ..self.clone()
        })
    }

    /// Whether any was run for this comparison.
    pub(super) fn ran(&self) -> bool {
        self.analyzers.iter().any(|(_, p)| *p != Progress::NotRun)
    }
}

/// What there is to show over the diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Status {
    /// The repository brings no analyzers.
    NoAnalyzers,
    /// The diff is of what a merge resolved, or of a conflict.
    Unsupported,
    /// The analyzers' file, or what the diff compares, couldn't be read: why.
    Failed(String),
    /// The user hasn't trusted the analyzers' file, or not as it is now.
    Untrusted(Arc<File>),
    Shown(Arc<Shown>),
}

/// What the diff compares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::repo) enum Compared {
    /// Not read yet.
    #[default]
    Unknown,
    /// Nothing that analyzers are asked about.
    Unsupported,
    Failed(String),
    Commits(Revisions),
    /// Uncommitted changes, and the commits made of them as they are now once that was needed.
    Uncommitted(Comparison, Option<Revisions>),
}

/// Numbers each read, so only the latest one's answer is taken.
static TICKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The annotations of the diff open.
#[derive(Default)]
pub(in crate::repo) struct Overlay {
    /// The reading of the diff (`DiffView::data_request`) and HEAD it was read for: a checkout
    /// can bring other analyzers.
    asked: Option<(u64, String)>,
    ticket: u64,
    compared: Compared,
    /// How many lines the diff had when the status was worked out: opening a fold shows more.
    placed: Option<usize>,
    status: Option<Status>,
}

impl Overlay {
    pub(in crate::repo) fn compared(&self) -> &Compared {
        &self.compared
    }

    pub(in crate::repo) fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    /// The annotations on line `i` of the diff.
    pub(super) fn notes(&self, data: &DiffData, i: usize) -> Option<(&Shown, &[Note])> {
        let Some(Status::Shown(shown)) = &self.status else {
            return None;
        };
        let line = data.lines.get(i)?;
        let at = match line.kind {
            Kind::Add | Kind::Context => (Side::New, line.new?),
            Kind::Del => (Side::Old, line.old?),
            _ => return None,
        };
        Some((shown, shown.lines.get(&at)?))
    }

    /// Forgets everything once annotations are off, however that was done.
    pub(super) fn sync(&mut self, on: bool) {
        if !on && self.asked.is_some() {
            *self = Self::default();
        }
    }

    /// Starts a read for `reading` of the diff at `head`; returns its ticket. The marks go: they
    /// may be of other lines. Anything else said stays until the answer, as long as HEAD does:
    /// with uncommitted changes that is often, and analyzers that run can be cancelled.
    pub(in crate::repo) fn begin(&mut self, reading: u64, head: &str) -> u64 {
        let same = self.asked.as_ref().is_some_and(|(_, at)| at == head);
        let status = self.status.take();
        *self = Self {
            status: status.filter(|_| same).and_then(|status| match status {
                Status::Shown(shown) => Some(Status::Shown(Arc::new(shown.unconfirmed()?))),
                other => Some(other),
            }),
            asked: Some((reading, head.to_owned())),
            ticket: TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
            ..Self::default()
        };
        self.ticket
    }

    /// Takes the answer of read `ticket`, unless a later read (or the toggle) replaced it.
    /// Returns whether it took it.
    pub(in crate::repo) fn accept(&mut self, ticket: u64, compared: Compared) -> bool {
        let latest = self.ticket == ticket;
        if latest {
            self.compared = compared;
            self.placed = None;
        }
        latest
    }

    /// Asks for everything again: the analyzers' file isn't what it was.
    pub(in crate::repo) fn reload(&mut self) {
        self.asked = None;
    }

    /// What it shows changed: worked out again, the old staying until then.
    pub(in crate::repo) fn forget(&mut self) {
        self.placed = None;
    }

    /// Shows `status`, worked out for the diff's `lines` lines.
    pub(in crate::repo) fn settle(&mut self, lines: usize, status: Status) {
        self.placed = Some(lines);
        self.status = Some(status);
    }
}

impl RepoTab {
    /// Starts reading what the open diff's annotations need at `head`: the diff it is of, and
    /// the ticket of the read.
    pub(in crate::repo) fn begin_diff_annotations(&mut self, head: &str) -> Option<(DiffKey, u64)> {
        let view = self.diff.as_mut()?;
        let ticket = view.annotations.begin(view.data_request, head);
        Some((view.key.clone(), ticket))
    }

    /// What the diff of `key` compares, unless another one is open or a later read was begun
    /// by now: whether it was taken.
    pub(in crate::repo) fn annotations_arrived(
        &mut self,
        key: &DiffKey,
        ticket: u64,
        compared: Compared,
    ) -> bool {
        let view = self.diff.as_mut().filter(|view| view.key == *key);
        view.is_some_and(|view| view.annotations.accept(ticket, compared))
    }

    /// Shows `status`, worked out for the `lines` lines of the open diff.
    pub(in crate::repo) fn settle_diff_annotations(&mut self, lines: usize, status: Status) {
        if let Some(view) = &mut self.diff {
            view.annotations.settle(lines, status);
        }
    }

    /// What the open diff's annotations show changed: they are worked out again.
    pub(in crate::repo) fn forget_diff_annotations(&mut self) {
        if let Some(view) = &mut self.diff {
            view.annotations.forget();
        }
    }

    /// The analyzers' file isn't what it was: the open diff asks for everything again.
    pub(in crate::repo) fn reload_diff_annotations(&mut self) {
        if let Some(view) = &mut self.diff {
            view.annotations.reload();
        }
    }
}

/// Asks for what is missing to show the annotations, while they are on.
pub(super) fn request(view: &DiffView, head: &str, on: bool, acts: &mut Vec<Action>) {
    let Some(Ok(data)) = view.data.as_ref().filter(|_| on) else {
        return;
    };
    let overlay = &view.annotations;
    let read = |(reading, at): &(u64, String)| *reading == view.data_request && at == head;
    let act = if !overlay.asked.as_ref().is_some_and(read) {
        AnnotationsAct::Load
    } else if overlay.compared != Compared::Unknown && overlay.placed != Some(data.lines.len()) {
        AnnotationsAct::Place
    } else {
        return;
    };
    acts.push(Action::Diff(DiffAct::Annotations(act)));
}

impl RepoTab {
    /// Turns the analyzers' annotations on or off in every diff.
    pub(in crate::repo) fn toggle_diff_annotations(&mut self, ctx: &egui::Context) {
        let mut settings = Settings::get(ctx);
        settings.diff_annotations = !settings.diff_annotations;
        settings.set(ctx);
        if let Some(view) = &mut self.diff {
            view.annotations.sync(false);
        }
    }
}
