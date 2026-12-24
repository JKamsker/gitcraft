//! The window's background work. Answers to anything but the latest request are dropped.

use super::{Checked, Generators};
use crate::git::{self, GeneratorOutcome, RunStop};
use crate::repo::RepoTab;
use crate::repo::popout::shorten;

/// The most characters shown of a line: it is laid out in every frame it shows.
const LINE_SHOWN: usize = 5000;

fn shorten_lines(lines: &mut [String]) {
    for line in lines.iter_mut().filter(|line| line.len() > LINE_SHOWN) {
        *line = shorten(line, LINE_SHOWN);
    }
}

impl Generators {
    /// Takes in a finished check: every file that differs is picked to be staged.
    pub(super) fn finish(&mut self, mut result: Result<Checked, String>) {
        self.stop = None;
        for report in result.iter_mut().flat_map(|c| &mut c.check.reports) {
            shorten_lines(&mut report.lines);
        }
        self.diffs.clear();
        self.picked = (result.iter())
            .flat_map(|checked| &checked.check.reports)
            .filter(|report| report.outcome == GeneratorOutcome::Stale)
            .flat_map(|report| report.files.iter().map(|file| file.path.clone()))
            .collect();
        self.result = Some(result);
        // The index may have moved while they ran.
        self.outdate();
    }
}

impl RepoTab {
    pub(super) fn read_generator_definitions(&mut self, ctx: &egui::Context) {
        let state = &mut self.test_lane.generators;
        state.reads += 1;
        state.reading = true;
        let read = state.reads;
        let path = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
            move || {
                if crate::remote::is_remote(&path) {
                    return Err(crate::i18n::text("staged-remote").to_owned());
                }
                git::read_generators(&path)
            },
            move |tab, definitions, _| {
                let state = &mut tab.test_lane.generators;
                if state.reads == read {
                    state.reading = false;
                    state.definitions = Some(definitions);
                }
            },
        );
    }

    /// Runs the definitions shown, if they are allowed. The run checks again that the snapshot
    /// holds the ones allowed.
    pub(super) fn run_generators(&mut self, ctx: &egui::Context) {
        let Some(allowed) = self.allowed_generators(ctx) else {
            return;
        };
        let state = &mut self.test_lane.generators;
        if state.busy() {
            return;
        }
        state.runs += 1;
        state.result = None;
        let run = state.runs;
        let stop = RunStop::default();
        state.stop = Some(stop.clone());
        state.running.clone_from(&allowed);
        let path = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
            move || {
                git::check_generators(&path, &allowed, &stop)
                    .map(|check| Checked { allowed, check })
            },
            move |tab, result, ctx| {
                if tab.test_lane.generators.runs == run {
                    tab.test_lane.generators.finish(result);
                    tab.verify_generators(ctx);
                }
            },
        );
    }

    /// While the window shows: reads what may have changed again, and whether the result still
    /// is of what is staged.
    pub(super) fn verify_generators(&mut self, ctx: &egui::Context) {
        let state = &mut self.test_lane.generators;
        if !state.open || !state.outdated || state.verifying || state.busy() || state.reading {
            return;
        }
        let ran = match &state.result {
            Some(Ok(checked)) => Some((checked.allowed.clone(), checked.check.key.clone())),
            _ => None,
        };
        state.verifying = true;
        let (epoch, run) = (state.epoch, state.runs);
        let path = self.path.clone();
        self.then_or(
            ctx,
            false,
            |_| false,
            move || ran.is_none_or(|(allowed, key)| git::generators_current(&path, &allowed, &key)),
            move |tab, current, _| {
                let state = &mut tab.test_lane.generators;
                state.verifying = false;
                if state.epoch == epoch && state.runs == run {
                    state.outdated = false;
                    state.stale = !current;
                }
            },
        );
        self.read_generator_definitions(ctx);
    }

    pub(super) fn read_generated_diff(&mut self, file: String, ctx: &egui::Context) {
        let state = &mut self.test_lane.generators;
        let Some(Ok(checked)) = &state.result else {
            return;
        };
        if state.diffs.contains_key(&file) {
            return;
        }
        state.diffs.insert(file.clone(), None);
        let run = state.runs;
        let staged = checked.check.key.tree.clone();
        let generated = checked.check.generated.clone();
        let (path, name) = (self.path.clone(), file.clone());
        self.then_or(
            ctx,
            false,
            Err,
            move || {
                let mut lines = git::generated_diff(&path, &staged, &generated, &name)?;
                shorten_lines(&mut lines);
                Ok(lines)
            },
            move |tab, diff, _| {
                let state = &mut tab.test_lane.generators;
                if state.runs == run {
                    state.diffs.insert(file, Some(diff));
                }
            },
        );
    }
}
