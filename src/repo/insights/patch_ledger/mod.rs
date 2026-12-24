//! Patch ledger (#173 item 16): the changes the fork carries on purpose, why, and what Git says
//! of each now. Checking changes nothing; the ledger is written only when the user saves an
//! entry, points it at a rewritten commit, chooses a branch, or confirms taking an entry out.

mod form;
#[cfg(test)]
mod tests;
mod view;
mod words;

use egui::Ui;

use super::common::{self, Slot, SlotState};
use super::{InsightsAct, Kind};
use crate::i18n::text;
use crate::insights::patch_ledger::{self as ledger, Change, Entry, Loaded, Report};
use crate::repo::{Action, Dialog, RepoTab};

/// What the view keeps.
#[derive(Default)]
pub(crate) struct State {
    read: Slot<Loaded>,
    report: Slot<Report>,
    /// The entry being written.
    form: Option<Entry>,
    saving: bool,
    /// Why the last change wasn't saved.
    refused: Option<String>,
}

impl State {
    /// The entry for the commit of `form`, a new one, when there is one already.
    fn known(&self, form: &Entry) -> Option<Entry> {
        let mut entries = self.read.ready()?.ledger.entries.iter();
        entries
            .find(|e| form.id == 0 && e.commit == form.commit)
            .cloned()
    }

    /// What is being written stays; what was read of the repository doesn't.
    pub(super) fn retire_repository(&mut self) {
        *self = Self {
            form: self.form.take(),
            ..Self::default()
        };
    }
}

/// What the view asks for.
#[derive(Clone, Debug)]
pub(crate) enum Act {
    /// Open the page to write a commit down: its hash and its title.
    Record(String, String),
    /// Write in the form for the entry with this id.
    Edit(u64),
    /// Close the form.
    Cancel,
    Save,
    Change(Change),
    /// Ask before taking the entry with this id out.
    AskRemove(u64),
}

fn act(a: Act) -> Action {
    Action::Insights(InsightsAct::PatchLedger(a))
}

impl RepoTab {
    fn patch_ledger_state(&mut self) -> Option<&mut State> {
        self.insights.as_mut().map(|v| &mut v.patch_ledger)
    }

    /// The entry of a commit's menu that writes it down in the ledger.
    pub(in crate::repo) fn patch_ledger_item(
        &self,
        ui: &mut Ui,
        hash: &str,
        summary: &str,
        acts: &mut Vec<Action>,
    ) {
        if crate::menu_item::MenuItem::new(text("patch-ledger-menu"))
            .icon("book-open")
            .show(ui)
            .on_hover_text(text("patch-ledger-menu-tip"))
            .clicked()
        {
            acts.push(act(Act::Record(hash.to_owned(), summary.to_owned())));
        }
    }

    pub(super) fn patch_ledger_load(&mut self, ctx: &egui::Context) {
        let repo = self.path.clone();
        let Some(state) = self.patch_ledger_state() else {
            return;
        };
        let first = state.read.value.is_none();
        let request = state.read.start();
        state.refused = None;
        self.insight_then(
            ctx,
            move || ledger::load(&repo),
            move |tab, loaded, ctx| {
                let Some(state) = tab.patch_ledger_state() else {
                    return;
                };
                if !state.read.accept(request, loaded) {
                    return;
                }
                if first && let Some(known) = state.form.as_ref().and_then(|f| state.known(f)) {
                    state.form = Some(known);
                }
                tab.patch_ledger_check(ctx);
            },
        );
    }

    /// Asks Git about the patches of the ledger read.
    fn patch_ledger_check(&mut self, ctx: &egui::Context) {
        let repo = self.path.clone();
        let Some(state) = self.patch_ledger_state() else {
            return;
        };
        let Some(ledger) = state.read.ready().map(|l| l.ledger.clone()) else {
            return;
        };
        let request = state.report.start();
        self.insight_then(
            ctx,
            move || ledger::check(&repo, &ledger),
            move |tab, report, _| {
                if let Some(state) = tab.patch_ledger_state() {
                    state.report.accept(request, report);
                }
            },
        );
    }

    pub(super) fn patch_ledger_act(&mut self, act: Act, ctx: &egui::Context) {
        if let Act::Record(commit, summary) = act {
            let form = Entry {
                commit,
                purpose: summary,
                ..Entry::default()
            };
            self.patch_ledger_record(form, ctx);
            return;
        }
        let Some(state) = self.patch_ledger_state() else {
            return;
        };
        let entry = |state: &State, id: u64| {
            let entries = &state.read.ready()?.ledger.entries;
            entries.iter().find(|e| e.id == id).cloned()
        };
        match act {
            Act::Record(..) => {}
            Act::Edit(id) => {
                state.form = entry(state, id);
                state.refused = None;
            }
            Act::Cancel => {
                state.form = None;
                state.refused = None;
            }
            Act::Save => {
                if let Some(mut entry) = state.form.clone() {
                    if entry.id == 0 {
                        entry.added = crate::git::now();
                    }
                    self.patch_ledger_change(Change::Put(entry), ctx);
                }
            }
            Act::Change(change) => self.patch_ledger_change(change, ctx),
            Act::AskRemove(id) => {
                if let Some(entry) = entry(state, id) {
                    self.open_dialog(remove_dialog(&entry), ctx);
                }
            }
        }
    }

    /// Shows the form for `form`, a new entry; for one written down already, its own.
    fn patch_ledger_record(&mut self, form: Entry, ctx: &egui::Context) {
        self.open_insights_at(Kind::PatchLedger, ctx, |view| {
            let state = &mut view.patch_ledger;
            let known = state.known(&form);
            state.form = Some(known.unwrap_or(form));
            state.refused = None;
        });
    }

    /// Makes `change` to the ledger as it was read, then checks what it holds now.
    fn patch_ledger_change(&mut self, change: Change, ctx: &egui::Context) {
        let repo = self.path.clone();
        let Some(state) = self.patch_ledger_state().filter(|s| !s.saving) else {
            return;
        };
        let Some(loaded) = state.read.ready().filter(|_| !state.read.loading).cloned() else {
            return;
        };
        state.saving = true;
        state.refused = None;
        let of_form = matches!(change, Change::Put(_));
        let request = state.read.start();
        self.insight_then(
            ctx,
            move || ledger::change(&repo, &loaded, change).map_err(|e| (e, loaded)),
            move |tab, result, ctx| {
                let Some(state) = tab.patch_ledger_state() else {
                    return;
                };
                state.saving = false;
                // Refused, the ledger is what it was, and the form still open.
                let (loaded, refused) = match result {
                    Ok(loaded) => (loaded, None),
                    Err((why, loaded)) => (loaded, Some(why)),
                };
                if !state.read.accept(request, Ok(loaded)) {
                    return;
                }
                let saved = refused.is_none();
                state.refused = refused;
                if saved {
                    if of_form {
                        state.form = None;
                    }
                    tab.patch_ledger_check(ctx);
                }
            },
        );
    }

    /// Esc: closes the form, if it is open (`false` closes the page).
    pub(super) fn patch_ledger_back(&mut self) -> bool {
        self.patch_ledger_state()
            .is_some_and(|s| s.form.take().is_some())
    }

    pub(super) fn patch_ledger_ui(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let branches = self.insight_branches();
        let tips = self.insight_tips();
        let Some(view) = self.insights.as_mut() else {
            return;
        };
        let table = view.table;
        let state = &mut view.patch_ledger;
        match common::slot_state(ui, &state.read, text("patch-ledger-what")) {
            SlotState::Retry => {
                acts.push(Action::Insights(InsightsAct::Reload));
                return;
            }
            SlotState::Waiting => return,
            SlotState::Ready => {}
        }
        if let Some(report) = state.report.ready_mut().filter(|_| !tips.is_empty()) {
            report.provenance.check_tips(|name| tips.get(name).cloned());
        }
        egui::ScrollArea::vertical()
            .id_salt("patch-ledger")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                view::head(ui, state, &branches, acts);
                form::show(ui, state, acts);
                view::entries(ui, state, table, acts);
            });
    }
}

/// Taking `entry` out is asked first: nothing else ever does it.
fn remove_dialog(entry: &Entry) -> Dialog {
    let body = crate::i18n::message(
        "patch-ledger-remove-body",
        &[
            ("purpose", entry.purpose.as_str().into()),
            ("commit", crate::repo::short(&entry.commit).into()),
        ],
    );
    Dialog::confirm(
        text("patch-ledger-remove-title"),
        body,
        text("patch-ledger-remove-button"),
        Vec::new(),
        None,
    )
    .instead(act(Act::Change(Change::Remove(entry.id))), Vec::new())
}
