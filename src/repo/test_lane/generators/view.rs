//! The window: the definitions and the consent they need, the run, and each generator's files
//! that differ from the staged ones, with their diffs and a tick to stage them.

use egui::{Color32, RichText, Ui};

use super::{Generators, action};
use crate::git::{
    Definitions, GENERATORS_FILE, GeneratedFile, Generator, GeneratorOutcome, GeneratorReport,
};
use crate::i18n::{message, text};
use crate::repo::{Action, RepoTab};
use crate::theme::{self, Tokens};

type Act = super::GeneratorAct;

/// What a repository that has none is shown to start from.
const EXAMPLE: &str = r#"{ "generators": [ {
  "name": "API client",
  "command": "protoc --go_out=client api.proto",
  "outputs": ["client"],
  "tool": { "check": "protoc --version", "version": "25.1" }
} ] }"#;

/// The most files named of those a generator left alone.
const LEFT_NAMED: usize = 3;

impl RepoTab {
    pub(in crate::repo) fn generators_window(
        &mut self,
        ctx: &egui::Context,
        acts: &mut Vec<Action>,
    ) {
        if !self.test_lane.generators.open {
            return;
        }
        self.verify_generators(ctx);
        let allowed = self.allowed_generators(ctx).is_some();
        let idle = self.busy_op.is_none();
        let mut open = true;
        egui::Window::new(text("generators-title"))
            .id(egui::Id::new(("generated-files", &self.path)))
            .open(&mut open)
            .default_size([620.0, 600.0])
            .collapsible(false)
            .show(ctx, |ui| {
                let state = &mut self.test_lane.generators;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| body(ui, state, allowed, idle, acts));
            });
        if !open {
            acts.push(action(Act::Close));
        }
    }
}

fn say(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

fn code(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::mono(12.0))).wrap());
}

fn body(ui: &mut Ui, state: &mut Generators, allowed: bool, idle: bool, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    say(ui, text("generators-intro"), t.text_dim);
    ui.add_space(6.0);
    // Whatever became of the definitions since: what runs can be stopped.
    if state.stop.is_some() {
        running(ui, acts);
    }
    match &state.definitions {
        None => {
            ui.add(crate::spinner::Spinner::new());
        }
        Some(Err(error)) => {
            say(ui, error, t.danger);
            read_again(ui, state, acts);
        }
        Some(Ok(None)) => {
            say(
                ui,
                message("generators-none", &[("file", GENERATORS_FILE.into())]),
                t.text,
            );
            code(ui, EXAMPLE);
            read_again(ui, state, acts);
        }
        Some(Ok(Some(definitions))) if !allowed => {
            consent(ui, definitions, state.busy(), acts);
        }
        Some(Ok(Some(definitions))) => {
            egui::CollapsingHeader::new(message(
                "generators-allowed",
                &[("count", definitions.generators.len().into())],
            ))
            .show(ui, |ui| {
                shown(ui, definitions);
                if ui
                    .button(text("generators-withdraw"))
                    .on_hover_text(text("generators-withdraw-tip"))
                    .clicked()
                {
                    acts.push(action(Act::Withdraw));
                }
            });
            let button = egui::Button::new(text("generators-run"));
            if ui.add_enabled(!state.busy(), button).clicked() {
                acts.push(action(Act::Run));
            }
        }
    }
    results(ui, state, idle, acts);
}

fn read_again(ui: &mut Ui, state: &Generators, acts: &mut Vec<Action>) {
    let button = egui::Button::new(text("generators-read-again"));
    if ui.add_enabled(!state.reading, button).clicked() {
        acts.push(action(Act::Read));
    }
}

/// The definitions as they would run, and what allowing them means.
fn consent(ui: &mut Ui, definitions: &Definitions, busy: bool, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    say(
        ui,
        message("generators-ask", &[("file", GENERATORS_FILE.into())]),
        t.warning,
    );
    ui.add_space(4.0);
    shown(ui, definitions);
    ui.add_space(4.0);
    say(ui, text("generators-ask-limits"), t.text_dim);
    ui.horizontal(|ui| {
        let any = !definitions.generators.is_empty();
        let allow = egui::Button::new(text("generators-allow"));
        if ui.add_enabled(any && !busy, allow).clicked() {
            acts.push(action(Act::Allow(definitions.digest.clone())));
        }
        if ui.button(text("generators-refuse")).clicked() {
            acts.push(action(Act::Close));
        }
    });
}

fn shown(ui: &mut Ui, definitions: &Definitions) {
    let t = Tokens::get(ui.ctx());
    for generator in &definitions.generators {
        definition(ui, generator);
    }
    if !definitions.covered.is_empty() {
        let files = definitions.covered.join(", ");
        say(
            ui,
            message("generators-covered", &[("files", files.into())]),
            t.text_dim,
        );
    }
    if !definitions.open.is_empty() {
        let files = definitions.open.join(", ");
        say(
            ui,
            message("generators-open-files", &[("files", files.into())]),
            t.warning,
        );
    }
}

fn definition(ui: &mut Ui, generator: &Generator) {
    let t = Tokens::get(ui.ctx());
    ui.add(egui::Label::new(RichText::new(&generator.name).strong()).wrap());
    if let Some(tool) = &generator.tool {
        code(ui, &tool.check);
        say(
            ui,
            message(
                "generators-pinned",
                &[("version", tool.version.clone().into())],
            ),
            t.text_dim,
        );
    }
    code(ui, &generator.command);
    say(
        ui,
        message(
            "generators-outputs",
            &[("paths", generator.outputs.join(", ").into())],
        ),
        t.text_dim,
    );
    ui.add_space(4.0);
}

fn running(ui: &mut Ui, acts: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.add(crate::spinner::Spinner::new());
        ui.label(text("generators-running"));
        if ui.button(text("generators-stop")).clicked() {
            acts.push(action(Act::Stop));
        }
    });
}

fn results(ui: &mut Ui, state: &mut Generators, idle: bool, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let current = !state.stale && !state.outdated;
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
    if !current {
        let key = if state.outdated {
            "staged-verifying"
        } else {
            "generators-stale-result"
        };
        say(ui, text(key), t.warning);
    }
    for report in &checked.check.reports {
        outcome(ui, report);
        for file in &report.files {
            let mut picked = state.picked.contains(&file.path);
            let label = format!("{}  {}", file.change, file.path);
            if ui.checkbox(&mut picked, label).changed() {
                if picked {
                    state.picked.insert(file.path.clone());
                } else {
                    state.picked.remove(&file.path);
                }
            }
            diff(ui, file, state.diffs.get(&file.path), acts);
        }
        if !report.lines.is_empty() {
            egui::CollapsingHeader::new(text("generators-output"))
                .id_salt(("generator-output", &report.name))
                .show(ui, |ui| code(ui, &report.lines.join("\n")));
        }
        ui.add_space(6.0);
    }
    if checked.check.reports.iter().all(|r| r.files.is_empty()) {
        return;
    }
    let button = egui::Button::new(message(
        "generators-stage",
        &[("count", state.picked.len().into())],
    ));
    let can = current && idle && !busy && !state.picked.is_empty();
    if ui
        .add_enabled(can, button)
        .on_hover_text(text("generators-stage-tip"))
        .clicked()
    {
        acts.push(action(Act::Stage));
    }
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
            let mut named = files[..files.len().min(LEFT_NAMED)].join(", ");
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
    if unfolded.openness > 0.0 && read.is_none() {
        acts.push(action(Act::Diff(file.path.clone())));
    }
}
