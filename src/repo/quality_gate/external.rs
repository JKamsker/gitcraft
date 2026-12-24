//! The repository's own analyzers on the diff open (#173 item 17): which there are, whether the
//! user trusted them, their runs and what the diff shows of them
//! (`repo::diff::annotations`). They run only when asked to, only once trusted, and a run is
//! kept with the exact commits and the exact file it was made with, so it is never shown for
//! others.

mod place;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod view_tests;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use super::RepoTab;
use crate::analysis::external::config::{self, File, Runnable};
use crate::analysis::external::request::{self, Comparison, Prepared};
use crate::analysis::external::{Failure, Report, Revisions, run};
use crate::repo::DiffKey;
use crate::repo::diff::annotations::{AnnotationsAct, Compared, Progress, Status};
use crate::tasks::Scope;

/// The comparisons whose results are kept.
const KEPT: usize = 8;
/// So many analyzers run at once, of whatever comparison; the others wait.
const AT_ONCE: usize = 2;

/// The analyzers' file as read; none, or why not.
type Read = Result<Option<Arc<File>>, String>;

#[derive(Default)]
pub(super) struct State {
    /// The analyzers' file as last read, by the read of this number.
    file: Option<(u64, Read)>,
    /// Newest last.
    runs: VecDeque<Run>,
    /// Numbers reads and runs.
    number: u64,
    /// The analyzers started and not ended, those told to stop included.
    live: usize,
}

/// The analyzers of one file run on one comparison.
struct Run {
    number: u64,
    revisions: Revisions,
    /// The analyzers' file it is of.
    digest: String,
    analyzers: Vec<(Runnable, Progress)>,
    prepared: Option<Arc<Prepared>>,
    /// Ends its analyzers with it.
    scope: Scope,
}

impl Run {
    fn active(&self) -> bool {
        let active = |p: &Progress| matches!(p, Progress::Waiting | Progress::Running);
        self.analyzers.iter().any(|(_, p)| active(p))
    }

    /// Ends what hasn't, as `failure`.
    fn end(&mut self, failure: &Failure) {
        self.scope.0.cancel();
        for (_, progress) in &mut self.analyzers {
            if matches!(progress, Progress::Waiting | Progress::Running) {
                *progress = Progress::Failed(failure.clone());
            }
        }
    }
}

impl State {
    pub(super) fn busy(&self) -> bool {
        self.live > 0 || self.runs.iter().any(Run::active)
    }

    fn next(&mut self) -> u64 {
        self.number += 1;
        self.number
    }

    /// The run of the file `digest` on `revisions`.
    fn run_of(&self, revisions: &Revisions, digest: &str) -> Option<&Run> {
        self.runs
            .iter()
            .find(|r| r.revisions == *revisions && r.digest == digest)
    }

    fn run_mut(&mut self, number: u64) -> Option<&mut Run> {
        self.runs.iter_mut().find(|r| r.number == number)
    }

    /// Adds `run` in place of an earlier one on the same comparison, dropping the oldest that
    /// ended when there are too many.
    fn add(&mut self, run: Run) {
        self.runs.retain(|r| r.revisions != run.revisions);
        if self.runs.len() >= KEPT {
            let ended = self.runs.iter().position(|r| !r.active()).unwrap_or(0);
            self.runs.remove(ended);
        }
        self.runs.push_back(run);
    }
}

fn trust_id(repo: &Path) -> egui::Id {
    egui::Id::new(("repository-analyzers-trust", repo))
}

/// The digest of the analyzers' file the user trusted for the repository `repo`, kept with the
/// app's state, out of the repository's reach.
fn trusted_digest(ctx: &egui::Context, repo: &Path) -> Option<String> {
    ctx.data_mut(|d| d.get_persisted::<String>(trust_id(repo)))
}

/// What the diff `key` compares, when that is two commits.
fn comparison(key: &DiffKey) -> Option<Comparison> {
    match key {
        DiffKey::Commit { hash, .. } => Some(Comparison::Commit(hash.clone())),
        DiffKey::Range {
            from, to: Some(to), ..
        } => Some(Comparison::Range {
            from: from.clone(),
            to: to.clone(),
        }),
        // Uncommitted changes, and a merge's own resolution.
        DiffKey::Range { to: None, .. } | DiffKey::Work(_) | DiffKey::Remerge { .. } => None,
    }
}

impl RepoTab {
    pub(in crate::repo) fn diff_annotations(&mut self, act: AnnotationsAct, ctx: &egui::Context) {
        match act {
            AnnotationsAct::Toggle => return self.toggle_diff_annotations(ctx),
            AnnotationsAct::Load => return self.load_diff_annotations(ctx),
            AnnotationsAct::Place => return self.place_diff_annotations(ctx),
            AnnotationsAct::Trust(digest) => {
                ctx.data_mut(|d| d.insert_persisted(trust_id(&self.path), digest));
            }
            AnnotationsAct::Distrust => {
                ctx.data_mut(|d| d.remove::<String>(trust_id(&self.path)));
                for run in &mut self.quality_gate.external.runs {
                    run.end(&Failure::Cancelled);
                }
            }
            AnnotationsAct::Run => self.run_analyzers(ctx),
            AnnotationsAct::Cancel => {
                if let Some(Compared::Commits(of)) =
                    self.diff.as_ref().map(|v| v.annotations.compared())
                {
                    let runs = self.quality_gate.external.runs.iter_mut();
                    runs.filter(|r| r.revisions == *of)
                        .for_each(|r| r.end(&Failure::Cancelled));
                }
                // Others run in their place once they ended.
            }
        }
        if let Some(view) = self.diff.as_mut() {
            view.annotations.forget();
        }
    }

    /// Reads which analyzers the repository brings now, and what the diff open compares.
    fn load_diff_annotations(&mut self, ctx: &egui::Context) {
        let Some(view) = self.diff.as_mut() else {
            return;
        };
        let ticket = view.annotations.begin(view.data_request, &self.refs.head);
        let key = view.key.clone();
        let number = self.quality_gate.external.next();
        let (repo, comparison) = (self.path.clone(), comparison(&key));
        self.then_or(
            ctx,
            false,
            |why| (Err(why.clone()), Compared::Failed(why)),
            move || {
                crate::git::offline(|| {
                    let compared = match comparison.map(|c| request::resolve(&repo, &c)) {
                        None => Compared::NoCommits,
                        Some(Ok(revisions)) => Compared::Commits(revisions),
                        Some(Err(why)) => Compared::Failed(why),
                    };
                    (config::read(&repo).map(|f| f.map(Arc::new)), compared)
                })
            },
            move |tab, (file, compared), _| {
                let external = &mut tab.quality_gate.external;
                if external.file.as_ref().is_none_or(|(n, _)| *n < number) {
                    // What another file listed isn't shown any more, so it couldn't be
                    // cancelled either. One that couldn't be read may be the same.
                    if let Ok(file) = &file {
                        let digest = file.as_ref().map(|f| &f.digest);
                        let others = external.runs.iter_mut();
                        others
                            .filter(|r| Some(&r.digest) != digest)
                            .for_each(|r| r.end(&Failure::Changed));
                    }
                    external.file = Some((number, file));
                }
                if let Some(view) = tab.diff.as_mut()
                    && view.key == key
                {
                    view.annotations.accept(ticket, compared);
                }
            },
        );
    }

    /// Works out what the diff open shows of the analyzers.
    fn place_diff_annotations(&mut self, ctx: &egui::Context) {
        let trusted = trusted_digest(ctx, &self.path);
        let external = &self.quality_gate.external;
        let Some(view) = self.diff.as_mut() else {
            return;
        };
        let Some((_, file)) = &external.file else {
            view.annotations.reload();
            return;
        };
        let Some(Ok(data)) = &view.data else {
            return;
        };
        let status = match (file, view.annotations.compared()) {
            (Ok(None), _) => Status::NoAnalyzers,
            (Err(why), _) | (_, Compared::Failed(why)) => Status::Failed(why.clone()),
            (_, Compared::Unknown) => return,
            (Ok(Some(file)), compared) => {
                match (&file.analyzers, file.trusted(trusted.as_deref()), compared) {
                    (Err(why), ..) => Status::Failed(why.clone()),
                    (_, None, _) => Status::Untrusted(Arc::clone(file)),
                    (_, Some(analyzers), Compared::Commits(of)) => {
                        let run = external.run_of(of, &file.digest);
                        let shown = place::shown(of, analyzers, run, view.key.path(), data);
                        Status::Shown(Arc::new(shown))
                    }
                    _ => Status::NoCommits,
                }
            }
        };
        let lines = data.lines.len();
        view.annotations.settle(lines, status);
    }

    /// Runs the analyzers on what the diff open compares, when the user trusted them and they
    /// aren't already.
    fn run_analyzers(&mut self, ctx: &egui::Context) {
        let trusted = trusted_digest(ctx, &self.path);
        let Some(Compared::Commits(revisions)) =
            self.diff.as_ref().map(|v| v.annotations.compared())
        else {
            return;
        };
        let external = &mut self.quality_gate.external;
        let Some((_, Ok(Some(file)))) = &external.file else {
            return;
        };
        let Some(analyzers) = file.trusted(trusted.as_deref()) else {
            return;
        };
        if external
            .run_of(revisions, &file.digest)
            .is_some_and(Run::active)
        {
            return;
        }
        let analyzers = analyzers.analyzers().map(|a| (a, Progress::Waiting));
        let run = Run {
            number: 0,
            revisions: revisions.clone(),
            digest: file.digest.clone(),
            analyzers: analyzers.collect(),
            prepared: None,
            scope: Scope::default(),
        };
        let number = external.next();
        external.add(Run { number, ..run });
        let (repo, revisions) = (self.path.clone(), revisions.clone());
        self.then_or(
            ctx,
            false,
            Err,
            move || crate::git::offline(|| request::prepare(&repo, &revisions)),
            move |tab, prepared, ctx| {
                if let Some(run) = tab.quality_gate.external.run_mut(number) {
                    match prepared {
                        Ok(prepared) => run.prepared = Some(Arc::new(prepared)),
                        Err(why) => run.end(&Failure::NotRun(why)),
                    }
                }
                tab.next_analyzers(ctx);
            },
        );
    }

    /// Starts those that wait and may run now, the oldest run's first.
    fn next_analyzers(&mut self, ctx: &egui::Context) {
        let mut start = Vec::new();
        let external = &mut self.quality_gate.external;
        let mut free = AT_ONCE.saturating_sub(external.live);
        for run in &mut external.runs {
            let Some(prepared) = &run.prepared else {
                continue;
            };
            let waiting = run.analyzers.iter_mut().enumerate();
            for (i, (analyzer, progress)) in waiting
                .filter(|(_, (_, p))| *p == Progress::Waiting)
                .take(free)
            {
                *progress = Progress::Running;
                free -= 1;
                external.live += 1;
                start.push((
                    (run.number, i),
                    analyzer.clone(),
                    Arc::clone(prepared),
                    run.scope.0.clone(),
                ));
            }
        }
        for (at, analyzer, prepared, cancel) in start {
            let repo = self.path.clone();
            self.then_or_slowly(
                ctx,
                |why| Err(Failure::NotRun(why)),
                move || run::run(&repo, &analyzer, &prepared, &cancel),
                move |tab, result, ctx| {
                    tab.analyzer_ended(at, result);
                    tab.next_analyzers(ctx);
                },
            );
        }
        if let Some(view) = self.diff.as_mut() {
            view.annotations.forget();
        }
        ctx.request_repaint();
    }

    /// Takes what analyzer `i` of run `number` gave, unless it was cancelled meanwhile.
    fn analyzer_ended(&mut self, (number, i): (u64, usize), result: Result<Report, Failure>) {
        let external = &mut self.quality_gate.external;
        external.live = external.live.saturating_sub(1);
        if let Some(run) = external.run_mut(number)
            && let Some((_, progress)) = run.analyzers.get_mut(i)
            && *progress == Progress::Running
        {
            let changed = result == Err(Failure::Changed);
            *progress = match result {
                Ok(report) => Progress::Done(Arc::new(report)),
                Err(failure) => Progress::Failed(failure),
            };
            if changed && let Some(view) = self.diff.as_mut() {
                view.annotations.reload();
            }
        }
    }
}
