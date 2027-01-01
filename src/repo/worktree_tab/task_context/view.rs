//! The task context's window: how the saved context stands (branch moved or gone, unreadable),
//! the issue link, the next step, the commands, the pinned paths and commit ranges (see `pins`
//! and `ranges`), and _Save_ / _Remove_ / _Check again_; the contexts whose branch is gone come
//! last (see `leftovers`).

use egui::{RichText, Ui};

use super::check::{Branch, Freshness};
use super::store::{Problem, Saved};
use super::{Draft, Read, TaskAct, Window};
use crate::repo::{Action, RepoTab};
use crate::theme::Tokens;

/// How a line of the window's status reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    Warning,
    Danger,
}

/// What the window says about what was read.
pub(super) fn status(read: &Result<Read, String>, now: i64) -> Vec<(String, Tone)> {
    let read = match read {
        Ok(read) => read,
        Err(e) => {
            let text =
                crate::i18n::message("task-context-read-failed", &[("error", e.clone().into())]);
            return vec![(text, Tone::Danger)];
        }
    };
    let saved = match &read.saved {
        Ok(Some(saved)) => saved,
        Ok(None) => return vec![(crate::i18n::text("task-context-none").into(), Tone::Plain)],
        Err(Problem::Damaged(why)) => {
            let text = crate::i18n::message("task-context-damaged", &[("why", why.clone().into())]);
            return vec![(text, Tone::Warning)];
        }
        Err(Problem::Newer(version)) => {
            let text =
                crate::i18n::message("task-context-newer", &[("version", (*version).into())]);
            return vec![(text, Tone::Warning)];
        }
    };
    let mut lines = vec![(saved_line(saved, now), Tone::Plain)];
    if let Some(fresh) = &read.fresh {
        lines.extend(branch_line(saved, fresh));
    }
    lines
}

fn saved_line(saved: &Saved, now: i64) -> String {
    let when = crate::git::relative_time(saved.saved, now);
    match &saved.tip {
        Some(tip) => crate::i18n::message(
            "task-context-saved-at",
            &[
                ("when", when.into()),
                ("commit", short(tip).into()),
                ("worktree", saved.worktree.clone().into()),
            ],
        ),
        None => crate::i18n::message(
            "task-context-saved-when",
            &[
                ("when", when.into()),
                ("worktree", saved.worktree.clone().into()),
            ],
        ),
    }
}

fn branch_line(saved: &Saved, fresh: &Freshness) -> Option<(String, Tone)> {
    let from = saved
        .tip
        .as_deref()
        .map_or_else(String::new, |t| short(t).to_owned());
    match &fresh.branch {
        Branch::Unchanged => None,
        Branch::Gone => Some((crate::i18n::text("task-context-gone").into(), Tone::Danger)),
        Branch::Moved { to, commits } => {
            let args = [("from", from.into()), ("to", short(to).to_owned().into())];
            let text = match commits {
                Some(n) => {
                    let mut args = args.to_vec();
                    args.push(("count", (*n).into()));
                    crate::i18n::message("task-context-moved", &args)
                }
                None => crate::i18n::message("task-context-rewritten", &args),
            };
            Some((text, Tone::Warning))
        }
    }
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

impl RepoTab {
    /// _Task context…_ in a local branch's menu; its next step as the hover text, if it has one.
    pub(in crate::repo) fn task_context_menu_item(
        &self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
        branch: &str,
    ) {
        let item = crate::menu_item::MenuItem::new(crate::i18n::text("task-context-menu"))
            .icon("book-open")
            .show(ui);
        let tip = match self.task_context.next_step(branch) {
            Some(step) if !step.is_empty() => crate::i18n::message(
                "task-context-menu-next",
                &[("step", step.to_owned().into())],
            ),
            _ => crate::i18n::text("task-context-menu-tip").to_owned(),
        };
        if item.on_hover_text(tip).clicked() {
            acts.push(Action::TaskContext(TaskAct::Open(Some(branch.to_owned()))));
        }
    }

    pub(in crate::repo) fn task_context_window_id(&self) -> egui::Id {
        egui::Id::new(("task-context", &self.path))
    }

    /// Closes the window for Esc, unless something typed in it isn't saved; whether it is open.
    /// While a save runs, what the fields held before it is no longer what is saved.
    pub(in crate::repo) fn escape_task_context(&self, acts: &mut Vec<Action>) -> bool {
        let Some(window) = &self.task_context.window else {
            return false;
        };
        let closes = window.untouched() && !window.saves();
        acts.extend(closes.then_some(Action::TaskContext(TaskAct::Close)));
        true
    }

    /// Each frame: reads the switcher's next steps when due, and draws the window if it is open.
    pub(in crate::repo) fn task_context_window(
        &mut self,
        ctx: &egui::Context,
        acts: &mut Vec<Action>,
    ) {
        self.refresh_task_index(ctx);
        self.recheck_task_branch(ctx);
        let checked_out_here = self.refs.current.clone();
        let id = self.task_context_window_id();
        let Some(window) = &mut self.task_context.window else {
            return;
        };
        let mut open = true;
        egui::Window::new(crate::i18n::message(
            "task-context-title",
            &[("branch", window.branch.clone().into())],
        ))
        .id(id)
        .open(&mut open)
        .default_width(480.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let here = checked_out_here.as_deref() == Some(window.branch.as_str());
            body(ui, window, here, acts);
        });
        if !open {
            acts.push(Action::TaskContext(TaskAct::Close));
        }
    }
}

/// The height the window keeps for its title, what is said above the fields and the buttons.
const AROUND_FIELDS: f32 = 260.0;

fn body(ui: &mut Ui, window: &mut Window, here: bool, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(420.0);
    let say = |ui: &mut Ui, text: &str, tone: Tone| {
        let color = match tone {
            Tone::Plain => t.text_dim,
            Tone::Warning => t.warning,
            Tone::Danger => t.danger,
        };
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
    };
    if window.unavailable {
        say(ui, crate::i18n::text("task-context-remote"), Tone::Plain);
        return;
    }
    say(ui, crate::i18n::text("task-context-intro"), Tone::Plain);
    match &window.read {
        None => {
            ui.horizontal(|ui| {
                ui.add(crate::spinner::Spinner::new());
                say(ui, crate::i18n::text("task-context-reading"), Tone::Plain);
            });
        }
        Some(read) => {
            let notes = super::leftovers::notes(window);
            for (text, tone) in status(read, super::now()).into_iter().chain(notes) {
                say(ui, &text, tone);
            }
        }
    }
    ui.add_space(8.0);
    // Many pins don't push the buttons off the screen.
    let room = ui.ctx().content_rect().height() - AROUND_FIELDS;
    egui::ScrollArea::vertical()
        .max_height(room.max(120.0))
        .min_scrolled_height(room.max(120.0))
        .show(ui, |ui| {
            fields(ui, window, here, acts);
            ui.add_space(6.0);
            let fresh = match &window.read {
                Some(Ok(read)) => read.fresh.clone(),
                _ => None,
            };
            super::pins::show(ui, window, fresh.as_ref(), here, acts, &say);
            ui.add_space(6.0);
            let ranges = fresh.map(|f| f.ranges).unwrap_or_default();
            super::ranges::show(ui, window, &ranges, acts, &say);
        });
    ui.add_space(10.0);
    buttons(ui, window, acts);
    if let Some((text, failed)) = &window.said {
        // It may quote a whole context.
        egui::ScrollArea::vertical()
            .id_salt("task-context-said")
            .max_height(120.0)
            .show(ui, |ui| {
                say(ui, text, if *failed { Tone::Danger } else { Tone::Plain });
            });
    }
    super::leftovers::show(ui, window, acts);
}

/// The text fields have names of their own: the lines above come and go, and the field typed in
/// is to keep the keyboard.
fn fields(ui: &mut Ui, window: &mut Window, here: bool, acts: &mut Vec<Action>) {
    let draft = &mut window.draft;
    ui.label(crate::i18n::text("task-context-next-step"));
    ui.add(
        egui::TextEdit::multiline(&mut draft.next_step)
            .id_salt("task-context-next-step")
            .hint_text(crate::i18n::text("task-context-next-step-hint"))
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(crate::i18n::text("task-context-commands"));
        let any = !draft.commands.trim().is_empty();
        if ui
            .add_enabled(
                any,
                egui::Button::new(crate::i18n::text("task-context-copy")),
            )
            .clicked()
        {
            ui.ctx().copy_text(draft.commands.trim().to_owned());
        }
        // Where the branch is checked out: elsewhere they would run on other files.
        let run = egui::Button::new(crate::i18n::text("task-context-run"));
        let why_not = if here {
            crate::i18n::text("task-context-run-none").to_owned()
        } else {
            let branch = [("branch", window.branch.clone().into())];
            crate::i18n::message("task-context-run-elsewhere", &branch)
        };
        if ui
            .add_enabled(any && here, run)
            .on_hover_text(crate::i18n::text("task-context-run-tip"))
            .on_disabled_hover_text(why_not)
            .clicked()
        {
            acts.push(Action::TaskContext(TaskAct::Run));
        }
    });
    ui.add(
        egui::TextEdit::multiline(&mut draft.commands)
            .id_salt("task-context-commands")
            .hint_text(crate::i18n::text("task-context-commands-hint"))
            .code_editor()
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    ui.label(crate::i18n::text("task-context-issue"));
    ui.add(
        egui::TextEdit::singleline(&mut draft.issue)
            .id_salt("task-context-issue")
            .hint_text(crate::i18n::text("task-context-issue-hint"))
            .desired_width(f32::INFINITY),
    );
}

fn buttons(ui: &mut Ui, window: &Window, acts: &mut Vec<Action>) {
    let busy = window.pending.is_some();
    let saved = match &window.read {
        Some(Ok(read)) => Draft::of_stored(&read.saved),
        _ => Draft::default(),
    };
    let changed = saved.task() != window.draft.task() || !window.new_range.trim().is_empty();
    ui.horizontal(|ui| {
        let label = crate::i18n::text("task-context-save");
        if crate::repo::widgets::primary_button(ui, label, !busy, 80.0).clicked() {
            acts.push(Action::TaskContext(TaskAct::Save));
        }
        let issue = window.draft.issue.trim();
        let web = issue.starts_with("https://") || issue.starts_with("http://");
        let open = egui::Button::new(crate::i18n::text("task-context-open-issue"));
        if ui.add_enabled(web, open).clicked() {
            acts.push(Action::OpenUrl(issue.to_owned()));
        }
        let again = egui::Button::new(crate::i18n::text("task-context-check-again"));
        if ui.add_enabled(!busy, again).clicked() {
            acts.push(Action::TaskContext(TaskAct::Refresh));
        }
        let remove = egui::Button::new(crate::i18n::text("task-context-remove"));
        if ui.add_enabled(!busy, remove).clicked() {
            acts.push(Action::TaskContext(TaskAct::Delete));
        }
        if busy {
            ui.add(crate::spinner::Spinner::new());
        } else if changed && window.read.is_some() {
            let t = Tokens::get(ui.ctx());
            ui.label(RichText::new(crate::i18n::text("task-context-unsaved")).color(t.text_faint));
        }
    });
}
