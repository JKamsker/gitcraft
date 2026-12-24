//! The window: the definitions and the consent they need, and the run. See `results` for what
//! came of it.

use egui::{Color32, RichText, Ui};

use super::results::results;
use super::{Generators, action};
use crate::git::{Definitions, GENERATORS_FILE, Generator};
use crate::i18n::{message, text};
use crate::repo::popout::shorten;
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

/// The most files listed of those a consent covers or not: a repository can have any number.
const LISTED: usize = 20;
/// The most characters shown of a path.
const PATH_SHOWN: usize = 240;

impl RepoTab {
    pub(in crate::repo) fn generators_window(
        &mut self,
        ctx: &egui::Context,
        acts: &mut Vec<Action>,
    ) {
        self.stop_forbidden_run(ctx);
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

pub(super) fn say(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

/// `path` on one line, with what would mislead written out.
pub(super) fn path_shown(path: &str) -> String {
    let mut shown = String::new();
    for c in shorten(path, PATH_SHOWN).chars() {
        match c {
            '\'' | '"' => shown.push(c),
            _ => shown.extend(c.escape_debug()),
        }
    }
    shown
}

/// `said`, then the first of `files`, one to a line, and how many more there are.
fn listed(ui: &mut Ui, said: &'static str, files: &[String], color: Color32) {
    if files.is_empty() {
        return;
    }
    say(ui, text(said), color);
    let first = files.iter().take(LISTED);
    let lines: Vec<String> = first.map(|file| path_shown(file)).collect();
    code(ui, &lines.join("\n"));
    if files.len() > LISTED {
        let more = [("count", (files.len() - LISTED).into())];
        say(ui, message("generators-more", &more), color);
    }
}

pub(super) fn code(ui: &mut Ui, text: &str) {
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
        let allow = egui::Button::new(text("generators-allow"));
        if ui.add_enabled(!busy, allow).clicked() {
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
    let color = t.text_dim;
    listed(ui, "generators-covered", &definitions.covered, color);
    let color = t.warning;
    listed(ui, "generators-open-files", &definitions.open, color);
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
