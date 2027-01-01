//! The repository's own analyzers on the diff open (#173 item 17): which there are, whether the
//! user trusted them, their runs and what the diff shows of them
//! (`repo::diff::annotations`). They run only when asked to, only once trusted, and a run is
//! kept with the exact commits and the exact file it was made with, so it is never shown for
//! others. Uncommitted changes are made commits when a run is asked for (`changes`), and again
//! when a diff of them is read, to see whether they are still those, until they aren't.

mod changes;
#[cfg(test)]
mod changes_tests;
mod place;
mod runs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod view_tests;

use std::path::Path;
use std::sync::Arc;

use super::RepoTab;
use crate::analysis::external::config;
use crate::analysis::external::request::{self, Comparison};
use crate::analysis::external::{Failure, Report, run};
use crate::git::Area;
use crate::repo::DiffKey;
use crate::repo::diff::annotations::{AnnotationsAct, Compared, Progress, Status};
use crate::tasks::{self, Scope};

use runs::Run;
pub(super) use runs::State;

/// So many analyzers run at once, of whatever comparison; the others wait.
const AT_ONCE: usize = 2;

fn trust_id(repo: &Path) -> egui::Id {
    egui::Id::new(("repository-analyzers-trust", repo))
}

/// The digest of the analyzers' file the user trusted for the repository `repo`, kept with the
/// app's state, out of the repository's reach.
fn trusted_digest(ctx: &egui::Context, repo: &Path) -> Option<String> {
    ctx.data_mut(|d| d.get_persisted::<String>(trust_id(repo)))
}

/// What the diff `key` compares, when analyzers can be asked about it.
fn comparison(key: &DiffKey) -> Option<Comparison> {
    match key {
        DiffKey::Commit { hash, .. } => Some(Comparison::Commit(hash.clone())),
        DiffKey::Range {
            from, to: Some(to), ..
        } => Some(Comparison::Range {
            from: from.clone(),
            to: to.clone(),
        }),
        DiffKey::Range { from, to: None, .. } => Some(Comparison::Since(from.clone())),
        DiffKey::Work(file) => match file.area {
            Area::Staged => Some(Comparison::Staged),
            Area::Unstaged | Area::Untracked => Some(Comparison::Unstaged),
            Area::Conflicted => None,
        },
        // A merge's own resolution.
        DiffKey::Remerge { .. } => None,
    }
}

/// Whether `of` is of changes that aren't committed.
fn uncommitted(of: &Comparison) -> bool {
    !matches!(of, Comparison::Commit(_) | Comparison::Range { .. })
}

/// The commits that `of` compares in `repo`. Those of uncommitted changes are made only to
/// `look` whether they are still those of a run.
fn compared(repo: &Path, of: Comparison, look: bool) -> Compared {
    let uncommitted = uncommitted(&of);
    if uncommitted && !look {
        return Compared::Uncommitted(of, None);
    }
    match changes::resolve(repo, &of) {
        Ok(now) if uncommitted => Compared::Uncommitted(of, Some(now)),
        Ok(revisions) => Compared::Commits(revisions),
        Err(why) => Compared::Failed(why),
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
                // There may be a run of that file, from before another one was trusted: its
                // changes weren't looked at while it wasn't.
                let of = self.diff.as_ref().and_then(|view| comparison(&view.key));
                if of.is_some_and(|of| self.to_look_at(&of, ctx).is_some()) {
                    self.reload_diff_annotations();
                }
            }
            AnnotationsAct::Distrust => {
                ctx.data_mut(|d| d.remove::<String>(trust_id(&self.path)));
                let runs = &mut self.quality_gate.external.runs;
                // Ended with it. Nothing is kept that the changes would be compared with.
                runs.retain(|r| r.uncommitted.is_none());
                for run in runs {
                    run.end(&Failure::Cancelled);
                }
            }
            AnnotationsAct::Run => self.run_analyzers(ctx),
            AnnotationsAct::Cancel => {
                if let Some(view) = &self.diff {
                    // By what the diff is of: whether the changes are still those may not be
                    // known yet.
                    let of = comparison(&view.key).filter(uncommitted);
                    let compared = view.annotations.compared();
                    let runs = self.quality_gate.external.runs.iter_mut();
                    runs.filter(|r| match (&of, compared) {
                        (Some(_), _) => r.uncommitted == of,
                        (None, Compared::Commits(of)) => r.revisions.as_ref() == Some(of),
                        _ => false,
                    })
                    .for_each(|r| r.end(&Failure::Cancelled));
                }
                // Others run in their place once they ended.
            }
        }
        self.forget_diff_annotations();
    }

    /// Reads which analyzers the repository brings now, and what the diff open compares.
    fn load_diff_annotations(&mut self, ctx: &egui::Context) {
        let head = self.refs.head.clone();
        let Some((key, ticket)) = self.begin_diff_annotations(&head) else {
            return;
        };
        let number = self.quality_gate.external.next();
        let (repo, comparison) = (self.path.clone(), comparison(&key));
        // Why changes couldn't be taken is said of them as they were then.
        self.quality_gate
            .external
            .runs
            .retain(|r| r.active() || r.revisions.is_some() || r.uncommitted != comparison);
        let run = comparison.as_ref().and_then(|of| self.to_look_at(of, ctx));
        if let (Some(of), true) = (&comparison, run.is_some()) {
            // Meanwhile its analyzers show as running, and can be cancelled.
            self.annotations_arrived(&key, ticket, Compared::Uncommitted(of.clone(), None));
        }
        self.quality_gate.external.looking = Scope::default();
        let looking = self.quality_gate.external.looking.0.clone();
        let (number_of_run, digest) = run.unzip();
        let of = comparison.clone();
        self.then_or(
            ctx,
            false,
            |why| (Err(why.clone()), Compared::Failed(why)),
            move || {
                crate::git::offline(|| {
                    let file = config::read(&repo).map(|f| f.map(Arc::new));
                    // Nothing is written for a file that isn't the one trusted.
                    let now = file.as_ref().ok().and_then(Option::as_ref);
                    let look = digest.is_some() && now.map(|f| &f.digest) == digest.as_ref();
                    let compared = match comparison {
                        None => Compared::Unsupported,
                        Some(of) if look => {
                            tasks::with_cancellation(looking, || compared(&repo, of, look))
                        }
                        Some(of) => compared(&repo, of, look),
                    };
                    (file, compared)
                })
            },
            move |tab, (file, compared), _| {
                // What the changes of that run are now, or why they can't be taken.
                let (compared, looked) = match (compared, number_of_run, of) {
                    (Compared::Failed(why), Some(run), Some(of)) if file.is_ok() => {
                        (Compared::Uncommitted(of, None), Some((run, Err(why))))
                    }
                    (Compared::Uncommitted(of, Some(now)), Some(run), _) => {
                        let looked = Some((run, Ok(now.clone())));
                        (Compared::Uncommitted(of, Some(now)), looked)
                    }
                    (compared, ..) => (compared, None),
                };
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
                if tab.annotations_arrived(&key, ticket, compared)
                    && let Some((run, now)) = looked
                {
                    tab.quality_gate.external.looked(run, now);
                }
            },
        );
    }

    /// The run on the uncommitted changes `of`, by its number and its analyzers' file, when it
    /// has to be looked at whether they are still those it was asked about: not once they
    /// weren't, nor when that file isn't trusted any more.
    fn to_look_at(&self, of: &Comparison, ctx: &egui::Context) -> Option<(u64, String)> {
        let run = self.quality_gate.external.run_of_changes(of)?;
        let trusted = trusted_digest(ctx, &self.path)?;
        let look = run.checking(None) && run.digest == trusted;
        look.then(|| (run.number, run.digest.clone()))
    }

    /// Works out what the diff open shows of the analyzers.
    fn place_diff_annotations(&mut self, ctx: &egui::Context) {
        let trusted = trusted_digest(ctx, &self.path);
        let external = &self.quality_gate.external;
        let Some(view) = self.diff.as_ref() else {
            return;
        };
        let Some((_, file)) = &external.file else {
            self.reload_diff_annotations();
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
                    (.., Compared::Unsupported) => Status::Unsupported,
                    (_, Some(analyzers), of) => {
                        let run = external.run_for(of, &file.digest);
                        let shown = place::shown(of, analyzers, run, view.key.path(), data);
                        Status::Shown(Arc::new(shown))
                    }
                }
            }
        };
        let lines = data.lines.len();
        self.settle_diff_annotations(lines, status);
    }

    /// Runs the analyzers on what the diff open compares, when the user trusted them and they
    /// aren't already.
    fn run_analyzers(&mut self, ctx: &egui::Context) {
        let trusted = trusted_digest(ctx, &self.path);
        let Some(view) = self.diff.as_ref() else {
            return;
        };
        let compared = view.annotations.compared();
        let asked = match compared {
            Compared::Commits(revisions) => Ok(revisions.clone()),
            Compared::Uncommitted(of, _) => Err(of.clone()),
            _ => return,
        };
        let external = &mut self.quality_gate.external;
        let Some((_, Ok(Some(file)))) = &external.file else {
            return;
        };
        let Some(analyzers) = file.trusted(trusted.as_deref()) else {
            return;
        };
        if external
            .run_for(compared, &file.digest)
            .is_some_and(Run::active)
        {
            return;
        }
        let analyzers = analyzers.analyzers().map(|a| (a, Progress::Waiting));
        let run = Run {
            number: 0,
            revisions: asked.clone().ok(),
            uncommitted: asked.clone().err(),
            outdated: false,
            unchecked: None,
            digest: file.digest.clone(),
            analyzers: analyzers.collect(),
            prepared: None,
            scope: Scope::default(),
        };
        let number = external.next();
        let (repo, cancel) = (self.path.clone(), run.scope.0.clone());
        external.add(Run { number, ..run });
        let prepare = move || {
            let revisions = asked.or_else(|of| changes::resolve(&repo, &of))?;
            request::prepare(&repo, &revisions)
        };
        self.then_or(
            ctx,
            false,
            Err,
            move || tasks::with_cancellation(cancel, || crate::git::offline(prepare)),
            move |tab, prepared, ctx| {
                let external = &mut tab.quality_gate.external;
                let mut taken = None;
                if let Some(run) = external.run_mut(number) {
                    match prepared {
                        Ok(prepared) => {
                            run.revisions = Some(prepared.revisions.clone());
                            run.prepared = Some(Arc::new(prepared));
                            taken = run.uncommitted.clone();
                        }
                        Err(why) => run.end(&Failure::NotRun(why)),
                    }
                }
                if let Some(of) = taken {
                    tab.changes_taken(&of, ctx);
                }
                tab.next_analyzers(ctx);
            },
        );
    }

    /// The uncommitted changes `of` were taken for a run. A diff of them that is open may have
    /// been read before they were made: it is read again, and then looked at what it compares.
    fn changes_taken(&mut self, of: &Comparison, ctx: &egui::Context) {
        let open = self.diff.as_ref().and_then(|view| comparison(&view.key));
        if open.as_ref() == Some(of) {
            self.refresh_diff(ctx);
        }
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
        self.forget_diff_annotations();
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
            if changed {
                self.reload_diff_annotations();
            }
        }
    }
}
