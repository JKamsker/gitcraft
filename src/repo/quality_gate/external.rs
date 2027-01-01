//! The repository's own analyzers on the diff open (#173 item 17): which there are, whether the
//! user trusted them, their runs and what the diff shows of them
//! (`repo::diff::annotations`). They run only when asked to, only once trusted, and a run is
//! kept with the exact commits and the exact file it was made with, so it is never shown for
//! others. Uncommitted changes are made commits when a run is asked for (`changes`), and again
//! when a diff of them is read, to see whether they are still those.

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

/// The commits that `of` compares in `repo`. Those of uncommitted changes are made only when
/// `known`: a run was asked for on them, and may be of what they are now.
fn compared(repo: &Path, of: Comparison, known: bool) -> Compared {
    let uncommitted = !matches!(of, Comparison::Commit(_) | Comparison::Range { .. });
    if uncommitted && !known {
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
                let external = &mut self.quality_gate.external;
                if let Some(view) = &self.diff
                    && let Some((_, Ok(Some(file)))) = &external.file
                    && let Some((run, _)) =
                        external.run_for(view.annotations.compared(), &file.digest)
                {
                    let number = run.number;
                    if let Some(run) = external.run_mut(number) {
                        run.end(&Failure::Cancelled);
                    }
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
        // Only then is there something to compare uncommitted changes with.
        let ran =
            |tab: &RepoTab, of: &Comparison| tab.quality_gate.external.run_of_changes(of).is_some();
        let known = comparison.as_ref().is_some_and(|of| ran(self, of));
        self.then_or(
            ctx,
            false,
            |why| (Err(why.clone()), Compared::Failed(why)),
            move || {
                crate::git::offline(|| {
                    let compared = match comparison {
                        None => Compared::Unsupported,
                        Some(of) => compared(&repo, of, known),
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
                // Run since this read began: whether on these changes isn't known.
                let unknown = matches!(&compared, Compared::Uncommitted(of, None) if ran(tab, of));
                tab.annotations_arrived(&key, ticket, compared);
                if unknown {
                    tab.reload_diff_annotations();
                }
            },
        );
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
            .is_some_and(|(run, _)| run.active())
        {
            return;
        }
        let analyzers = analyzers.analyzers().map(|a| (a, Progress::Waiting));
        let run = Run {
            number: 0,
            revisions: asked.clone().ok(),
            uncommitted: asked.clone().err(),
            digest: file.digest.clone(),
            analyzers: analyzers.collect(),
            prepared: None,
            scope: Scope::default(),
        };
        let number = external.next();
        let (repo, key, cancel) = (self.path.clone(), view.key.clone(), run.scope.0.clone());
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
                match prepared {
                    Ok(prepared) => external.prepared(number, prepared),
                    Err(why) => {
                        if let Some(run) = external.run_mut(number) {
                            run.end(&Failure::NotRun(why));
                        }
                    }
                }
                tab.changes_taken(&key, number, ctx);
                tab.next_analyzers(ctx);
            },
        );
    }

    /// The uncommitted changes run `number` was asked for are known. The diff of them, when it
    /// is still open, may have been read before they were made: it is read again, and with it
    /// what it compares.
    fn changes_taken(&mut self, key: &DiffKey, number: u64, ctx: &egui::Context) {
        let external = &mut self.quality_gate.external;
        let taken = external
            .run_mut(number)
            .is_some_and(|run| run.uncommitted.is_some() && run.revisions.is_some());
        if taken && self.diff.as_ref().is_some_and(|view| view.key == *key) {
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
