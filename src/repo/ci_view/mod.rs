//! A commit's builds in the big area: its workflow runs (GitHub) or pipelines (GitLab), the
//! jobs of the one picked as a graph, the steps of the job picked on a time line, and running
//! the failed jobs again, cancelling and the failed jobs' log.

mod graph;
mod page;
mod palette;
mod steps;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::messages::spawn_or;
use super::{Msg, RepoTab};
use crate::ci::{self, CheckState, Job, Project, Run};
use crate::repo::navigate::CentralPage;

/// How often a run that's still going is read again.
const POLL: Duration = Duration::from_secs(10);
/// How soon a run is read again after it was re-run or cancelled.
const AFTER_ACTING: Duration = Duration::from_secs(3);

/// Numbers the reads of every tab's view, so an answer for an older one is told apart.
static REQUESTS: AtomicU64 = AtomicU64::new(0);

fn next_request() -> u64 {
    REQUESTS.fetch_add(1, Ordering::Relaxed) + 1
}

/// What the pipeline view asks for.
pub(crate) enum CiAct {
    SelectRun(Project, u64),
    SelectJob(u64),
    Reload,
    RerunFailed,
    Cancel,
    /// Show the log of the failed jobs, or hide it.
    ToggleLog,
}

pub(crate) struct CiView {
    pub(super) sha: String,
    request: u64,
    loading: bool,
    runs: Option<Result<Builds, String>>,
    /// Project of the selected run, retained independently of status refreshes.
    project: Option<Project>,
    /// The run shown, by id.
    run: Option<u64>,
    /// The jobs of a run (by id), the one shown once they're here.
    jobs: Option<(u64, Result<Vec<Job>, String>)>,
    /// The job whose steps are shown, by id.
    job: Option<u64>,
    /// The failed jobs' log, `Some(None)` while it's read.
    log: Option<Option<Result<String, String>>>,
    log_request: u64,
    /// When to read the run again, while it runs.
    next: Option<Instant>,
    /// It was seen running: once it has finished, the dots are read again.
    was_running: bool,
    /// The re-run or cancel under way, by request: only its own answer releases the buttons.
    acting: Option<u64>,
}

/// Runs retain their owning project; IDs can overlap between GitLab projects.
#[derive(Debug, Default)]
pub(super) struct Builds {
    runs: Vec<(Project, Run)>,
    errors: Vec<String>,
}

/// Searches every candidate, retaining readable runs and reporting partial failures.
fn read_builds(
    projects: Vec<Project>,
    mut read: impl FnMut(&Project) -> Result<Vec<Run>, String>,
) -> Result<Builds, String> {
    let mut builds = Builds::default();
    let mut answered = false;
    for project in projects {
        match read(&project) {
            Ok(runs) => {
                answered = true;
                builds
                    .runs
                    .extend(runs.into_iter().map(|run| (project.clone(), run)));
            }
            Err(e) => builds.errors.push(format!("{}: {e}", project.path)),
        }
    }
    if !answered {
        return Err(builds.errors.join("; "));
    }
    Ok(builds)
}

impl CiView {
    /// Selected run in its original project, even if the commit's status source changes.
    fn shown_run(&self) -> Option<&Run> {
        let builds = self.runs.as_ref()?.as_ref().ok()?;
        builds
            .runs
            .iter()
            .find(|(p, run)| Some(p) == self.project.as_ref() && Some(run.id) == self.run)
            .map(|(_, run)| run)
    }

    /// The jobs of the run shown, once they're here.
    fn shown_jobs(&self) -> Option<&Result<Vec<Job>, String>> {
        self.jobs
            .as_ref()
            .filter(|(run, _)| Some(*run) == self.run)
            .map(|(_, jobs)| jobs)
    }

    /// Whether either the selected run or one of its jobs is still active.
    fn running(&self) -> bool {
        let jobs = self.shown_jobs().and_then(|jobs| jobs.as_ref().ok());
        self.shown_run()
            .is_some_and(|run| run.state == CheckState::Running)
            || jobs.is_some_and(|jobs| jobs.iter().any(|j| j.state == CheckState::Running))
    }
}

impl RepoTab {
    /// Shows the builds of commit `sha` in the big area, run `run` first if it's given.
    pub(super) fn open_ci(&mut self, sha: String, run: Option<u64>, ctx: &egui::Context) {
        self.local_ci_context_default();
        if self.conflict.is_some() || self.rebase.is_some() {
            let editor = if self.conflict.is_some() {
                crate::i18n::text("repo-workflows-ci_view-open-ci-d509b2ee")
            } else {
                crate::i18n::text("repo-workflows-ci_view-open-ci-680d5c5f")
            };
            self.status = Some(crate::repo::Notice::plain((
                format!("Finish or close the {editor} first"),
                true,
            )));
            return;
        }
        self.take_central_area(CentralPage::Ci);
        self.ci_view = Some(CiView {
            sha,
            request: 0,
            loading: true,
            runs: None,
            project: None,
            run,
            jobs: None,
            job: None,
            log: None,
            log_request: 0,
            next: None,
            was_running: false,
            acting: None,
        });
        self.load_ci_view(ctx);
    }

    /// Reads the runs of the commit shown (again), then the jobs of the one shown.
    fn load_ci_view(&mut self, ctx: &egui::Context) {
        let projects = self
            .ci_view
            .as_ref()
            .map(|v| self.ci_projects_for(&v.sha))
            .unwrap_or_default();
        let Some(view) = &mut self.ci_view else {
            return;
        };
        view.next = None;
        if projects.is_empty() {
            view.loading = false;
            view.runs = Some(Err(crate::i18n::text(
                "repo-workflows-ci_view-load-ci-view-4c1d2d4e",
            )
            .to_owned()));
            return;
        };
        view.request = next_request();
        view.loading = true;
        let (request, path, sha) = (view.request, self.path.clone(), view.sha.clone());
        let failed = move |error| Msg::CiRuns(request, Err(error));
        spawn_or(&self.forge_sender(), ctx, failed, move || {
            Msg::CiRuns(
                request,
                read_builds(projects, |project| ci::runs(&path, project, &sha)),
            )
        });
    }

    /// The selected run's project, captured when the runs were loaded.
    fn ci_view_project(&self) -> Option<crate::ci::Project> {
        let view = self.ci_view.as_ref()?;
        view.shown_run()?;
        view.project.clone()
    }

    /// Reads jobs from the selected run's original project.
    fn load_ci_jobs(&mut self, ctx: &egui::Context) {
        let project = self.ci_view_project();
        let Some(view) = &mut self.ci_view else {
            return;
        };
        let (Some(project), Some(run)) = (project, view.run) else {
            return;
        };
        view.loading = true;
        let (request, path) = (view.request, self.path.clone());
        let failed = move |error| Msg::CiJobs(request, run, Err(error));
        spawn_or(&self.forge_sender(), ctx, failed, move || {
            Msg::CiJobs(request, run, ci::jobs(&path, &project, run))
        });
    }

    /// Accepts only the current run-list request and preserves selection by project and ID.
    pub(super) fn ci_runs_arrived(
        &mut self,
        request: u64,
        result: Result<Builds, String>,
        ctx: &egui::Context,
    ) {
        let Some(view) = self.ci_view.as_mut().filter(|v| v.request == request) else {
            return;
        };
        view.loading = false;
        if let Ok(builds) = &result {
            // Preserve the project together with the ID: pipeline IDs may overlap.
            let keep = builds.runs.iter().find(|(project, run)| {
                Some(run.id) == view.run && view.project.as_ref().is_none_or(|p| p == project)
            });
            let selected = keep.or_else(|| builds.runs.first());
            let project = selected.map(|(project, _)| project.clone());
            let run = selected.map(|(_, run)| run.id);
            if project != view.project || run != view.run {
                view.jobs = None;
                view.job = None;
                view.log = None;
                view.log_request = next_request();
            }
            view.project = project;
            view.run = run;
        }
        let load_jobs = result.as_ref().is_ok_and(|builds| !builds.runs.is_empty());
        // A read that failed while the run was going (the network blinked) is tried again,
        // rather than the view never being read again.
        if result.is_err() && view.was_running {
            view.next = Some(Instant::now() + POLL);
        }
        view.runs = Some(result);
        if load_jobs {
            self.load_ci_jobs(ctx);
        }
    }

    /// Accepts jobs only for the current request and selected run.
    pub(super) fn ci_jobs_arrived(
        &mut self,
        request: u64,
        run: u64,
        result: Result<Vec<Job>, String>,
        ctx: &egui::Context,
    ) {
        let Some(view) = self
            .ci_view
            .as_mut()
            .filter(|v| v.request == request && v.run == Some(run))
        else {
            return;
        };
        view.loading = false;
        if let Ok(jobs) = &result {
            // The job shown stays; else the first that failed, or the first.
            let keep = view.job.filter(|id| jobs.iter().any(|job| job.id == *id));
            let failed = jobs.iter().find(|job| job.state == CheckState::Failed);
            view.job = keep.or(failed.or(jobs.first()).map(|job| job.id));
        }
        let failed = result.is_err();
        view.jobs = Some((run, result));
        if view.running() || (failed && view.was_running) {
            view.next = Some(Instant::now() + POLL);
            view.was_running = true;
        } else if std::mem::take(&mut view.was_running) {
            // It has finished: the dots should say so too.
            self.load_ci(ctx);
        }
    }

    pub(super) fn ci_log_arrived(&mut self, request: u64, result: Result<String, String>) {
        if let Some(view) = self.ci_view.as_mut().filter(|v| v.log_request == request)
            && let Some(log) = &mut view.log
        {
            *log = Some(result);
        }
    }

    /// A re-run or a cancel went through, or didn't. What came of it is said either way; the
    /// view is released (and read again) only by the answer of its own `request`, not by one
    /// pressed in a view since replaced.
    pub(super) fn ci_acted(&mut self, request: u64, label: String, result: Result<(), String>) {
        self.status = Some(crate::repo::Notice::plain(match result {
            Ok(()) => (label, false),
            Err(e) => (format!("{label}: {e}"), true),
        }));
        if let Some(view) = self.ci_view.as_mut().filter(|v| v.acting == Some(request)) {
            view.acting = None;
            view.next = Some(Instant::now() + AFTER_ACTING);
        }
    }

    /// Reads the run shown again while it runs; called every frame.
    pub(super) fn poll_ci_view(&mut self, ctx: &egui::Context) {
        let Some(next) = self.ci_view.as_ref().and_then(|v| v.next) else {
            return;
        };
        let now = Instant::now();
        if now >= next {
            self.load_ci_view(ctx);
        } else {
            ctx.request_repaint_after(next - now);
        }
    }

    /// Applies a view action using the selected run's retained project.
    pub(super) fn ci_act(&mut self, act: CiAct, ctx: &egui::Context) {
        let project = self.ci_view_project();
        let Some(view) = &mut self.ci_view else {
            return;
        };
        match act {
            CiAct::SelectRun(project, id) => {
                if view.run != Some(id) || view.project.as_ref() != Some(&project) {
                    view.request = next_request();
                    view.project = Some(project);
                    view.run = Some(id);
                    view.jobs = None;
                    view.job = None;
                    view.log = None;
                    view.log_request = next_request();
                    self.load_ci_jobs(ctx);
                }
            }
            CiAct::SelectJob(id) => view.job = Some(id),
            CiAct::Reload => self.load_ci_view(ctx),
            CiAct::RerunFailed | CiAct::Cancel => {
                let (Some(project), Some(run)) = (project, view.shown_run().cloned()) else {
                    return;
                };
                if view.acting.is_some() {
                    return;
                }
                let request = next_request();
                view.acting = Some(request);
                let rerun = matches!(act, CiAct::RerunFailed);
                let path = self.path.clone();
                let what = format!("{} #{}", run.name, run.number);
                let label = crate::i18n::message(
                    if rerun {
                        "repo-workflows-ci_view-ci-act-da60943b"
                    } else {
                        "repo-workflows-ci_view-ci-act-07fe25a7"
                    },
                    &[("what", what.into())],
                );
                // Lost before it ran, it failed: the buttons are let go of, and it says why.
                let lost = label.clone();
                let failed = move |error| Msg::CiActed(request, lost, Err(error));
                spawn_or(&self.forge_sender(), ctx, failed, move || {
                    let result = if rerun {
                        ci::rerun_failed(&path, &project, run.id)
                    } else {
                        ci::cancel(&path, &project, run.id)
                    };
                    Msg::CiActed(request, label, result)
                });
            }
            CiAct::ToggleLog => {
                if view.log.take().is_some() {
                    return;
                }
                let (Some(project), Some(run)) = (project, view.run) else {
                    return;
                };
                let jobs = match view.shown_jobs() {
                    Some(Ok(jobs)) => jobs.clone(),
                    _ => Vec::new(),
                };
                view.log = Some(None);
                view.log_request = next_request();
                let (request, path) = (view.log_request, self.path.clone());
                let failed = move |error| Msg::CiLog(request, Err(error));
                spawn_or(&self.forge_sender(), ctx, failed, move || {
                    Msg::CiLog(request, ci::failed_log(&path, &project, run, &jobs))
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod act_tests;

#[cfg(test)]
mod stale_tests;
