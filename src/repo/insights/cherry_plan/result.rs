//! The planner's rehearsal: its test command, how it went, the combined patch it gives, and
//! picking it for real.

use egui::{RichText, Ui};

use super::view::commit_link;
use super::{Act, Choice, State, act};
use crate::git::{Tested, Verdict};
use crate::i18n::{message, text};
use crate::insights::cherry_plan::rehearse::{Outcome, Rehearsal};
use crate::repo::insights::common;
use crate::repo::{Action, DiffKey, short};
use crate::theme::Tokens;

/// So many files, and lines of output, are listed.
const SHOWN_FILES: usize = 200;
const SHOWN_LINES: usize = 40;

/// What is run on the result, and the button that plays it.
pub(super) fn command(ui: &mut Ui, state: &State, choice: &mut Choice, acts: &mut Vec<Action>) {
    let Some(picks) = state.plan.ready().map(|p| choice.picks(p).len()) else {
        return;
    };
    common::heading(ui, text("cherry-plan-rehearse-heading"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let label = ui.label(RichText::new(text("cherry-plan-command")).size(12.0));
        let command = choice.command.get_or_insert_default();
        ui.add_enabled(
            state.running.is_none(),
            egui::TextEdit::singleline(command)
                .hint_text(text("cherry-plan-command-hint"))
                .desired_width(280.0),
        )
        .labelled_by(label.id);
        if let Some(running) = &state.running {
            ui.add(crate::spinner::Spinner::new());
            let stopping = running.0.stopped();
            let label = if stopping {
                "cherry-plan-stopping"
            } else {
                "cherry-plan-stop"
            };
            let button = egui::Button::new(text(label));
            if ui.add_enabled(!stopping, button).clicked() {
                acts.push(act(Act::Stop));
            }
        } else if ui
            .button(message("cherry-plan-rehearse", &[("count", picks.into())]))
            .on_hover_text(text("cherry-plan-rehearse-tip"))
            .clicked()
        {
            acts.push(act(Act::Rehearse));
        }
    });
}

/// How the last rehearsal went; `ready`: what it gave can be picked onto the branch checked out,
/// or why not.
pub(super) fn rehearsal(
    ui: &mut Ui,
    state: &State,
    choice: &Choice,
    ready: Result<(), &'static str>,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    if let Some(error) = state.rehearsal.error() {
        ui.label(RichText::new(error).color(t.danger));
        return;
    }
    let Some(done) = state.rehearsal.ready() else {
        return;
    };
    if state.current(choice).is_none() {
        ui.label(RichText::new(text("cherry-plan-outdated")).color(t.warning));
    }
    match &done.outcome {
        Outcome::Clean {
            files,
            landed,
            empty,
            tip,
        } => {
            let args = [
                ("count", landed.len().into()),
                ("files", files.len().into()),
            ];
            ui.label(RichText::new(message("cherry-plan-clean", &args)).color(t.success));
            if !empty.is_empty() {
                let list: Vec<&str> = empty.iter().map(|hash| short(hash)).collect();
                let args = [
                    ("count", empty.len().into()),
                    ("commits", list.join(" ").into()),
                ];
                ui.label(message("cherry-plan-empty", &args));
            }
            tested(ui, done, &t);
            pick(ui, landed, ready, acts);
            common::heading(ui, text("cherry-plan-patch"));
            for file in files.iter().take(SHOWN_FILES) {
                let resp = ui.link(&file.path);
                if resp.on_hover_text(text("cherry-plan-open-patch")).clicked() {
                    acts.push(Action::OpenDiff(DiffKey::Range {
                        from: done.played.target.clone(),
                        to: Some(tip.clone()),
                        path: file.path.clone(),
                    }));
                }
            }
            let more = files.len().saturating_sub(SHOWN_FILES);
            if more > 0 {
                ui.label(message("cherry-plan-more", &[("count", more.into())]));
            }
        }
        Outcome::Stopped {
            step,
            commit,
            files,
            submodules,
        } => {
            stopped(ui, "cherry-plan-stopped", *step, done, commit, acts);
            for file in files.iter().take(SHOWN_FILES) {
                ui.label(RichText::new(file).monospace());
            }
            if !submodules.is_empty() {
                let files = submodules.join(", ");
                let said = message("cherry-plan-submodules", &[("files", files.into())]);
                ui.label(RichText::new(said).color(t.warning));
            }
        }
        Outcome::Failed {
            step,
            commit,
            error,
        } => {
            stopped(ui, "cherry-plan-failed", *step, done, commit, acts);
            ui.label(RichText::new(error).monospace());
        }
    }
    if let Some(why) = &done.left {
        let said = message("cherry-plan-left", &[("why", why.as_str().into())]);
        ui.label(RichText::new(said).color(t.warning));
    }
}

fn stopped(
    ui: &mut Ui,
    id: &str,
    step: usize,
    done: &Rehearsal,
    commit: &str,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    let args = [
        ("step", step.into()),
        ("of", done.played.picks.len().into()),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(message(id, &args)).color(t.danger));
        commit_link(ui, commit, acts);
    });
}

fn tested(ui: &mut Ui, done: &Rehearsal, t: &Tokens) {
    let Some(tested) = &done.tested else {
        ui.label(RichText::new(text("cherry-plan-untested")).color(t.text_dim));
        return;
    };
    let verdict = match tested {
        Tested::Ran { verdict, .. } | Tested::Known(verdict) => *verdict,
        Tested::NotRun(why) => {
            let said = message("cherry-plan-not-run", &[("why", why.as_str().into())]);
            ui.label(RichText::new(said).color(t.warning));
            return;
        }
    };
    let (id, color) = match verdict {
        Verdict::Good => ("cherry-plan-tests-pass", t.success),
        Verdict::Bad => ("cherry-plan-tests-fail", t.danger),
    };
    ui.label(RichText::new(text(id)).color(color));
    if let Tested::Ran { lines, .. } = tested
        && !lines.is_empty()
    {
        egui::CollapsingHeader::new(text("cherry-plan-output"))
            .id_salt("cherry-plan-output")
            .default_open(verdict == Verdict::Bad)
            .show(ui, |ui| {
                let from = lines.len().saturating_sub(SHOWN_LINES);
                ui.label(RichText::new(lines[from..].join("\n")).monospace());
            });
    }
}

/// Picking what was rehearsed onto the branch checked out, or its command to run elsewhere.
fn pick(ui: &mut Ui, landed: &[String], ready: Result<(), &'static str>, acts: &mut Vec<Action>) {
    if landed.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let label = message("cherry-plan-pick", &[("count", landed.len().into())]);
        if ui
            .add_enabled(ready.is_ok(), egui::Button::new(label))
            .on_disabled_hover_text(ready.err().unwrap_or_default())
            .clicked()
        {
            acts.push(act(Act::Pick));
        }
        if ui.button(text("cherry-plan-copy")).clicked() {
            acts.push(Action::CopyText(format!(
                "git cherry-pick {}",
                landed.join(" ")
            )));
        }
    });
}
