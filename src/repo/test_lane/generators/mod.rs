//! _Check generated files…_ (#173 item 11): whether the staged outputs of the repository's
//! generators are what the staged sources generate. The window shows the definitions staged in
//! `.gitcraft/generators.json`; nothing of them runs until the user allows exactly those, and
//! what differs then can be staged, file by file. See `git::check_generators` for the run.

mod jobs;
mod results;
mod stage;
#[cfg(test)]
mod tests;
mod view;

use std::collections::{BTreeMap, BTreeSet};

use crate::git::{self, Definitions, GeneratorCheck, RunStop};
use crate::repo::test_lane::LaneAct;
use crate::repo::{Action, RepoTab};
use crate::settings::Settings;

/// What the window asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GeneratorAct {
    Open,
    Close,
    /// Read the staged definitions again.
    Read,
    /// Allow the definitions of this digest, the ones shown, and run them.
    Allow(String),
    /// Take the consent back.
    Withdraw,
    Run,
    Stop,
    /// Read the diff of this generated file.
    Diff(String),
    /// Stage the files picked.
    Stage,
}

/// The tab's generator checks.
#[derive(Default)]
pub(super) struct Generators {
    open: bool,
    /// The definitions staged, as last read.
    definitions: Option<Result<Option<Definitions>, String>>,
    reads: u64,
    reading: bool,
    runs: u64,
    stop: Option<RunStop>,
    /// The digest of the definitions that run.
    running: String,
    result: Option<Result<Checked, String>>,
    /// The result is of another index or environment than the current one.
    stale: bool,
    /// Something changed that may have made it so; not looked at yet.
    outdated: bool,
    /// Numbers those changes, so that an answer from before one doesn't settle it.
    epoch: u64,
    verifying: bool,
    /// The files to stage.
    picked: BTreeSet<String>,
    diffs: BTreeMap<String, Diff>,
    staging: bool,
}

/// A check that ran, and the consent it ran under.
struct Checked {
    allowed: String,
    check: GeneratorCheck,
}

/// A generated file's diff; none while it is read.
type Diff = Option<Result<Vec<String>, String>>;

impl Generators {
    /// The index or environment may have changed.
    pub(super) fn outdate(&mut self) {
        self.outdated = true;
        self.epoch += 1;
    }

    fn busy(&self) -> bool {
        self.stop.is_some() || self.staging
    }

    fn stop_run(&self) {
        if let Some(stop) = &self.stop {
            stop.stop();
        }
    }

    fn shown(&self) -> Option<&Definitions> {
        self.definitions.as_ref()?.as_ref().ok()?.as_ref()
    }
}

impl Drop for Generators {
    fn drop(&mut self) {
        self.stop_run();
    }
}

fn action(act: GeneratorAct) -> Action {
    Action::TestLane(LaneAct::Generators(act))
}

impl RepoTab {
    pub(super) fn generator_palette_item(&self) -> Option<(String, String, Action)> {
        (!self.refs.head.is_empty()).then(|| {
            (
                crate::i18n::text("generators-open").to_owned(),
                crate::i18n::text("generators-palette-hint").to_owned(),
                action(GeneratorAct::Open),
            )
        })
    }

    pub(in crate::repo) fn generators_window_id(&self) -> egui::Id {
        egui::Id::new(("generated-files", &self.path))
    }

    /// Closes the window for Esc; whether it is open.
    pub(in crate::repo) fn escape_generators(&self, acts: &mut Vec<Action>) -> bool {
        let open = self.test_lane.generators.open;
        acts.extend(open.then(|| action(GeneratorAct::Close)));
        open
    }

    /// What a consent is kept under: the repository, whichever of its worktrees is shown.
    fn generator_repo(&self) -> String {
        self.repo_key().to_string_lossy().into_owned()
    }

    /// The digest of the definitions shown, when the user allowed exactly those.
    fn allowed_generators(&self, ctx: &egui::Context) -> Option<String> {
        let digest = &self.test_lane.generators.shown()?.digest;
        let settings = Settings::get(ctx);
        git::generators_allowed(&settings.allowed_generators, &self.generator_repo(), digest)
            .then(|| digest.clone())
    }

    /// Stops a run whose consent was taken back meanwhile, here or in the settings.
    pub(in crate::repo) fn stop_forbidden_run(&self, ctx: &egui::Context) {
        let state = &self.test_lane.generators;
        if state.stop.is_none() {
            return;
        }
        let allowed = &Settings::get(ctx).allowed_generators;
        if !git::generators_allowed(allowed, &self.generator_repo(), &state.running) {
            state.stop_run();
        }
    }

    pub(super) fn generator_act(&mut self, act: GeneratorAct, ctx: &egui::Context) {
        match act {
            GeneratorAct::Open => {
                self.test_lane.generators.open = true;
                self.read_generator_definitions(ctx);
            }
            GeneratorAct::Close => self.test_lane.generators.open = false,
            GeneratorAct::Read => self.read_generator_definitions(ctx),
            GeneratorAct::Allow(digest) => {
                let shown = self.test_lane.generators.shown();
                if shown.is_some_and(|d| d.digest == digest) {
                    self.keep_consent(Some(&digest), ctx);
                    self.run_generators(ctx);
                }
            }
            GeneratorAct::Withdraw => {
                self.keep_consent(None, ctx);
                self.test_lane.generators.stop_run();
            }
            GeneratorAct::Run => self.run_generators(ctx),
            GeneratorAct::Stop => self.test_lane.generators.stop_run(),
            GeneratorAct::Diff(path) => self.read_generated_diff(path, ctx),
            GeneratorAct::Stage => self.stage_generated(ctx),
        }
    }

    fn keep_consent(&self, digest: Option<&str>, ctx: &egui::Context) {
        let mut settings = Settings::get(ctx);
        let repo = self.generator_repo();
        git::allow_generators(&mut settings.allowed_generators, &repo, digest);
        settings.set(ctx);
    }
}
