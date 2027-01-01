//! The analyzers' file as read and their runs, by what they compare.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::analysis::external::config::{File, Runnable};
use crate::analysis::external::request::{Comparison, Prepared};
use crate::analysis::external::{Failure, Revisions};
use crate::repo::diff::annotations::{Compared, Progress};
use crate::tasks::Scope;

/// The comparisons whose results are kept.
pub(super) const KEPT: usize = 8;
/// The analyzers' file as read; none, or why not.
pub(super) type Read = Result<Option<Arc<File>>, String>;

#[derive(Default)]
pub(in crate::repo::quality_gate) struct State {
    /// The analyzers' file as last read, by the read of this number.
    pub(super) file: Option<(u64, Read)>,
    /// Newest last.
    pub(super) runs: VecDeque<Run>,
    /// Numbers reads and runs.
    number: u64,
    /// The analyzers started and not ended, those told to stop included.
    pub(super) live: usize,
}

/// The analyzers of one file run on one comparison.
pub(super) struct Run {
    pub(super) number: u64,
    /// What it compares; `None` until the uncommitted changes it is of were made commits.
    pub(super) revisions: Option<Revisions>,
    /// The comparison it was asked for, when that is of uncommitted changes: what it compares
    /// next may be something else.
    pub(super) uncommitted: Option<Comparison>,
    /// The analyzers' file it is of.
    pub(super) digest: String,
    pub(super) analyzers: Vec<(Runnable, Progress)>,
    pub(super) prepared: Option<Arc<Prepared>>,
    /// Ends its analyzers with it.
    pub(super) scope: Scope,
}

impl Run {
    pub(super) fn active(&self) -> bool {
        let active = |p: &Progress| matches!(p, Progress::Waiting | Progress::Running);
        self.analyzers.iter().any(|(_, p)| active(p))
    }

    /// Ends what hasn't, as `failure`.
    pub(super) fn end(&mut self, failure: &Failure) {
        self.scope.0.cancel();
        for (_, progress) in &mut self.analyzers {
            if matches!(progress, Progress::Waiting | Progress::Running) {
                *progress = Progress::Failed(failure.clone());
            }
        }
    }
}

impl State {
    pub(in crate::repo::quality_gate) fn busy(&self) -> bool {
        self.live > 0 || self.runs.iter().any(Run::active)
    }

    pub(super) fn next(&mut self) -> u64 {
        self.number += 1;
        self.number
    }

    /// The run of the file `digest` on `revisions`.
    pub(super) fn run_of(&self, revisions: &Revisions, digest: &str) -> Option<&Run> {
        self.runs
            .iter()
            .find(|r| r.revisions.as_ref() == Some(revisions) && r.digest == digest)
    }

    /// The last run asked for on the uncommitted changes `of`, whatever they were then.
    pub(super) fn run_of_changes(&self, of: &Comparison) -> Option<&Run> {
        let mut runs = self.runs.iter().rev();
        runs.find(|r| r.uncommitted.as_ref() == Some(of))
    }

    /// The run of the file `digest` to show for what a diff compares, and whether it is of
    /// uncommitted changes that are others by now.
    pub(super) fn run_for(&self, compared: &Compared, digest: &str) -> Option<(&Run, bool)> {
        let (of, now) = match compared {
            Compared::Commits(revisions) => (None, Some(revisions)),
            Compared::Uncommitted(of, now) => (Some(of), now.as_ref()),
            _ => return None,
        };
        let same = now.and_then(|now| self.run_of(now, digest));
        same.map(|run| (run, false)).or_else(|| {
            let run = self.run_of_changes(of?).filter(|r| r.digest == digest)?;
            Some((run, run.revisions.is_some()))
        })
    }

    /// Takes what run `number` compares, once that is known.
    pub(super) fn prepared(&mut self, number: u64, prepared: Prepared) {
        let revisions = Some(prepared.revisions.clone());
        self.runs
            .retain(|r| r.number == number || r.revisions != revisions);
        if let Some(run) = self.run_mut(number) {
            run.revisions = revisions;
            run.prepared = Some(Arc::new(prepared));
        }
    }

    pub(super) fn run_mut(&mut self, number: u64) -> Option<&mut Run> {
        self.runs.iter_mut().find(|r| r.number == number)
    }

    /// Adds `run` in place of an earlier one on the same comparison (the same uncommitted
    /// changes, also when they were others), dropping the oldest that ended when there are too
    /// many.
    pub(super) fn add(&mut self, run: Run) {
        self.runs.retain(|r| {
            let same = match &run.uncommitted {
                Some(of) => r.uncommitted.as_ref() == Some(of),
                None => r.revisions == run.revisions,
            };
            !same
        });
        if self.runs.len() >= KEPT {
            let ended = self.runs.iter().position(|r| !r.active()).unwrap_or(0);
            self.runs.remove(ended);
        }
        self.runs.push_back(run);
    }
}
