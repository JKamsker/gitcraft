//! What a check found: each generator's files that differ from the staged ones, with their diffs
//! and a tick to stage them.

use std::collections::BTreeSet;

use egui::{RichText, Ui};

use super::view::{code, path_shown, say};
use super::{Generators, action};
use crate::git::{GeneratedFile, GeneratorOutcome, GeneratorReport};
use crate::i18n::{message, text};
use crate::repo::Action;
use crate::theme::Tokens;

type Act = super::GeneratorAct;

/// The most files named of those a generator left alone.
const LEFT_NAMED: usize = 3;
/// The most files of a generator shown without being asked for.
const FILES_OPEN: usize = 50;

pub(super) fn results(ui: &mut Ui, state: &mut Generators, idle: bool, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let busy = state.busy();
    let checked = match &state.result {
        None => return,
        Some(Err(error)) => {
            ui.separator();
            say(ui, error, t.danger);
            return;
        }
        Some(Ok(checked)) => checked,
    };
    ui.separator();
    if let Some(error) = &checked.check.leftover {
        say(ui, error, t.warning);
    }
    if state.outdated {
        say(ui, text("staged-verifying"), t.warning);
    } else if state.stale {
        say(ui, text("generators-stale-result"), t.warning);
    }
    let reports = &checked.check.reports;
    if reports.iter().any(|report| !report.files.is_empty()) {
        // Staging looks again whether the result is of what is staged.
        let can = !state.stale && idle && !busy;
        pick(ui, reports, &mut state.picked, can, acts);
    }
    for report in reports {
        outcome(ui, report);
        let mut files = |ui: &mut Ui| {
            for file in &report.files {
                let mut picked = state.picked.contains(&file.path);
                let label = format!("{}  {}", file.change, path_shown(&file.path));
                if ui.checkbox(&mut picked, label).changed() {
                    if picked {
                        state.picked.insert(file.path.clone());
                    } else {
                        state.picked.remove(&file.path);
                    }
                }
                diff(ui, file, state.diffs.get(&file.path), acts);
            }
        };
        if report.files.len() > FILES_OPEN {
            let count = [("count", report.files.len().into())];
            egui::CollapsingHeader::new(message("generators-files", &count))
                .id_salt(("generator-files", &report.name))
                .show(ui, files);
        } else {
            files(ui);
        }
        if !report.lines.is_empty() {
            egui::CollapsingHeader::new(text("generators-output"))
                .id_salt(("generator-output", &report.name))
                .show(ui, |ui| code(ui, &report.lines.join("\n")));
        }
        ui.add_space(6.0);
    }
}

/// Picks all files or none, and stages the ones picked.
fn pick(
    ui: &mut Ui,
    reports: &[GeneratorReport],
    picked: &mut BTreeSet<String>,
    can: bool,
    acts: &mut Vec<Action>,
) {
    let files = || reports.iter().flat_map(|report| &report.files);
    ui.horizontal_wrapped(|ui| {
        let count = [("count", picked.len().into())];
        let stage = egui::Button::new(message("generators-stage", &count));
        let stage = ui.add_enabled(can && !picked.is_empty(), stage);
        if stage.on_hover_text(text("generators-stage-tip")).clicked() {
            acts.push(action(Act::Stage));
        }
        let all = picked.len() == files().count();
        let pick = if all {
            "generators-pick-none"
        } else {
            "generators-pick-all"
        };
        if ui.button(text(pick)).clicked() {
            picked.clear();
            if !all {
                picked.extend(files().map(|file| file.path.clone()));
            }
        }
    });
}

fn outcome(ui: &mut Ui, report: &GeneratorReport) {
    let t = Tokens::get(ui.ctx());
    let (said, color) = match &report.outcome {
        GeneratorOutcome::UpToDate => (text("generators-up-to-date").to_owned(), t.success),
        GeneratorOutcome::Stale => (
            message("generators-stale", &[("count", report.files.len().into())]),
            t.danger,
        ),
        GeneratorOutcome::LeftAlone(files) => {
            let first = files.iter().take(LEFT_NAMED);
            let mut named = first.map(|f| path_shown(f)).collect::<Vec<_>>().join(", ");
            if files.len() > LEFT_NAMED {
                named.push_str(", …");
            }
            let values = [("count", files.len().into()), ("files", named.into())];
            (message("generators-left-alone", &values), t.warning)
        }
        GeneratorOutcome::MissingTool => (text("generators-missing-tool").to_owned(), t.warning),
        GeneratorOutcome::WrongVersion { expected, found } => (
            message(
                "generators-wrong-version",
                &[
                    ("expected", expected.clone().into()),
                    ("found", found.clone().into()),
                ],
            ),
            t.warning,
        ),
        GeneratorOutcome::Failed(code) => (
            message(
                "generators-failed",
                &[(
                    "code",
                    code.map_or_else(|| "—".to_owned(), |c| c.to_string())
                        .into(),
                )],
            ),
            t.warning,
        ),
        GeneratorOutcome::NoOutput(paths) => (
            message(
                "generators-no-output",
                &[("paths", paths.join(", ").into())],
            ),
            t.warning,
        ),
        GeneratorOutcome::Error(error) => (error.clone(), t.warning),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&report.name).strong());
        ui.label(RichText::new(said).color(color));
        let seconds = format!("{:.1} s", report.elapsed.as_secs_f64());
        ui.label(RichText::new(seconds).color(t.text_faint));
    });
}

/// The file's diff, read when it is first unfolded.
fn diff(ui: &mut Ui, file: &GeneratedFile, read: Option<&super::Diff>, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let unfolded = egui::CollapsingHeader::new(text("generators-diff"))
        .id_salt(("generated-diff", &file.path))
        .show(ui, |ui| match read {
            None | Some(None) => {
                ui.add(crate::spinner::Spinner::new());
            }
            Some(Some(Err(error))) => say(ui, error, t.text_dim),
            Some(Some(Ok(lines))) => {
                let height = ui.text_style_height(&egui::TextStyle::Monospace);
                egui::ScrollArea::both()
                    .id_salt(("generated-diff-lines", &file.path))
                    .max_height(260.0)
                    .show_rows(ui, height, lines.len(), |ui, rows| {
                        for line in lines.get(rows).unwrap_or_default() {
                            let color = match line.as_bytes().first() {
                                Some(b'+') => t.success,
                                Some(b'-') => t.danger,
                                _ => t.text_dim,
                            };
                            let line = RichText::new(line).monospace().color(color);
                            ui.add(egui::Label::new(line).extend());
                        }
                    });
            }
        });
    // Told apart from the diffs of the other files without seeing the line above.
    unfolded.header_response.widget_info(|| {
        let label = format!("{}: {}", text("generators-diff"), path_shown(&file.path));
        egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, label)
    });
    if unfolded.openness > 0.0 && read.is_none() {
        acts.push(action(Act::Diff(file.path.clone())));
    }
}
