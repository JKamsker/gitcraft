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
    saving: bool,
    /// Why the last change wasn't saved, or a form not opened.
    refused: Option<String>,
    /// The form, or why it wasn't opened, is to be scrolled to.
    reveal: bool,
}

impl State {
    pub(super) fn retire_repository(&mut self) {
        *self = Self::default();
    }

    /// What is shown while the ledger is read again.
    pub(super) fn kept(&mut self) -> Self {
        Self {
            read: self.read.kept(),
            report: self.report.kept(),
            saving: false,
            refused: self.refused.take(),
            reveal: self.reveal,
        }
    }

    fn refuse(&mut self, why: String) {
        self.refused = Some(why);
        self.reveal = true;
    }

    fn entry(&self, is: impl Fn(&Entry) -> bool) -> Option<Entry> {
        let entries = &self.read.ready()?.ledger.entries;
        entries.iter().find(|e| is(e)).cloned()
    }
}

/// An entry being written, and as it was when its form was opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Form {
    entry: Entry,
    was: Entry,
}

impl Form {
    fn of(entry: Entry) -> Self {
        Self {
            was: entry.clone(),
            entry,
        }
    }

    /// Whether something was written that isn't saved.
    fn unsaved(&self) -> bool {
        self.entry != self.was
    }

    /// Whether `saved` says what is written here.
    fn is_saved_as(&self, saved: &Entry) -> bool {
        let same = Entry {
            id: saved.id,
            added: saved.added,
            commit: saved.commit.clone(),
            ..self.entry.clone()
        };
        let commit = self.entry.commit.trim();
        (self.entry.id == 0 || self.entry.id == saved.id)
            && !commit.is_empty()
            && saved.commit.starts_with(commit)
            && same == *saved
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

    /// Whether an entry of the ledger is being written and not saved: closing the tab loses it.
    pub(in crate::repo) fn patch_being_written(&self) -> bool {
        self.insight_drafts
            .patch
            .as_ref()
            .is_some_and(Form::unsaved)
    }

    pub(super) fn patch_ledger_load(&mut self, ctx: &egui::Context) {
        let repo = self.path.clone();
        // What a save gives is newer than what could be read meanwhile.
        let Some(state) = self.patch_ledger_state().filter(|s| !s.saving) else {
            return;
        };
        let request = state.read.start();
        state.refused = None;
        self.insight_or(
            ctx,
            Err,
            move || ledger::load(&repo),
            move |tab, loaded, ctx| {
                let state = tab.patch_ledger_state();
                if state.is_some_and(|s| s.read.accept(request, loaded)) {
                    tab.patch_ledger_match_form();
                    tab.patch_ledger_check(ctx);
                }
            },
        );
    }

    /// Has the form follow the ledger just read: one nothing was written in shows its entry as
    /// it is now, and one saved while the page was closed goes. What isn't saved stays.
    fn patch_ledger_match_form(&mut self) {
        let Some(state) = self.insights.as_ref().map(|v| &v.patch_ledger) else {
            return;
        };
        let Some(form) = self.insight_drafts.patch.as_ref() else {
            return;
        };
        let (id, commit) = (form.entry.id, &form.entry.commit);
        if form.unsaved() {
            if state.entry(|e| form.is_saved_as(e)).is_some() {
                self.insight_drafts.patch = None;
            }
        } else if id != 0 {
            self.insight_drafts.patch = state.entry(|e| e.id == id).map(Form::of);
        } else if let Some(known) = state.entry(|e| e.commit == *commit) {
            self.insight_drafts.patch = Some(Form::of(known));
        }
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
        match act {
            Act::Record(commit, summary) => {
                self.open_insights_at(Kind::PatchLedger, ctx, |_| {});
                let form = Entry {
                    commit,
                    purpose: summary,
                    ..Entry::default()
                };
                self.patch_ledger_open_form(form);
                self.patch_ledger_match_form();
            }
            Act::Edit(id) => {
                let state = self.patch_ledger_state();
                if let Some(entry) = state.and_then(|s| s.entry(|e| e.id == id)) {
                    self.patch_ledger_open_form(entry);
                }
            }
            Act::Cancel => {
                self.insight_drafts.patch = None;
                if let Some(state) = self.patch_ledger_state() {
                    state.refused = None;
                }
            }
            Act::Save => {
                if let Some(Form { mut entry, was }) = self.insight_drafts.patch.clone() {
                    if entry.id == 0 {
                        entry.added = crate::git::now();
                    }
                    let (entry, was) = (Box::new(entry), Box::new(was));
                    self.patch_ledger_change(Change::Put { entry, was }, ctx);
                }
            }
            Act::Change(change) => self.patch_ledger_change(change, ctx),
            Act::AskRemove(id) => {
                let state = self.patch_ledger_state();
                if let Some(entry) = state.and_then(|s| s.entry(|e| e.id == id)) {
                    self.open_dialog(remove_dialog(&entry), ctx);
                }
            }
        }
    }

    /// Shows the form for `entry`, unless another is being written and not saved.
    fn patch_ledger_open_form(&mut self, entry: Entry) {
        let unsaved = self.patch_being_written();
        let Some(state) = self.patch_ledger_state() else {
            return;
        };
        if unsaved {
            state.refuse(text("patch-ledger-unsaved").to_owned());
        } else {
            state.refused = None;
            state.reveal = true;
            self.insight_drafts.patch = Some(Form::of(entry));
        }
    }

    /// Makes `change` to the ledger as it was read, then checks what it holds now.
    fn patch_ledger_change(&mut self, change: Change, ctx: &egui::Context) {
        let repo = self.path.clone();
        let Some(state) = self.patch_ledger_state() else {
            return;
        };
        let still = !state.saving && !state.read.loading;
        let Some(loaded) = state.read.ready().filter(|_| still).cloned() else {
            state.refuse(text("patch-ledger-busy").to_owned());
            return;
        };
        state.saving = true;
        state.refused = None;
        let request = state.read.start();
        let made = change.clone();
        let before = loaded.clone();
        self.insight_or(
            ctx,
            move |error| (before, Some(error)),
            // Refused, the ledger is what it was.
            move || match ledger::change(&repo, &loaded, change) {
                Ok(changed) => (changed, None),
                Err(why) => (loaded, Some(why)),
            },
            move |tab, (loaded, refused), ctx| {
                let Some(state) = tab.patch_ledger_state() else {
                    return;
                };
                state.saving = false;
                if !state.read.accept(request, Ok(loaded)) {
                    return;
                }
                let saved = refused.is_none();
                if let Some(why) = refused {
                    state.refuse(why);
                }
                // Not saved, the form stays as it is.
                if saved {
                    tab.patch_ledger_changed(&made);
                    tab.patch_ledger_check(ctx);
                }
            },
        );
    }

    /// The form after `change` was saved.
    fn patch_ledger_changed(&mut self, change: &Change) {
        let form = &mut self.insight_drafts.patch;
        match change {
            // Another form may have been opened since.
            Change::Put { was, .. } => {
                form.take_if(|f| f.was == **was);
            }
            Change::Remove(id) => {
                form.take_if(|f| f.entry.id == *id);
            }
            Change::Follow { id, commit, .. } => {
                if let Some(form) = form.as_mut().filter(|f| f.entry.id == *id) {
                    form.entry.commit.clone_from(commit);
                    form.was.commit.clone_from(commit);
                }
            }
            Change::Upstream(_) | Change::Branch(_) => {}
        }
        self.patch_ledger_match_form();
    }

    /// Esc: closes the form, if one is open that nothing was written in; one with something in
    /// it stays (`false` closes the page).
    pub(super) fn patch_ledger_back(&mut self) -> bool {
        if self.patch_being_written() {
            if let Some(state) = self.patch_ledger_state() {
                state.refuse(text("patch-ledger-unsaved").to_owned());
            }
            return true;
        }
        self.insight_drafts.patch.take().is_some()
    }

    pub(super) fn patch_ledger_ui(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let branches = self.insight_branches();
        let tips = self.insight_tips();
        let Some(view) = self.insights.as_mut() else {
            return;
        };
        let table = view.table;
        let state = &mut view.patch_ledger;
        let read = common::slot_state(ui, &state.read, text("patch-ledger-what"));
        if read == SlotState::Retry {
            acts.push(Action::Insights(InsightsAct::Reload));
        }
        // What was written can be copied and cancelled though the ledger can't be read.
        if read != SlotState::Ready && state.read.error().is_none() {
            return;
        }
        if let Some(report) = state.report.ready_mut().filter(|_| !tips.is_empty()) {
            report.provenance.check_tips(|name| tips.get(name).cloned());
        }
        egui::ScrollArea::vertical()
            .id_salt("patch-ledger")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                view::head(ui, state, &branches, acts);
                form::show(ui, state, &mut self.insight_drafts.patch, acts);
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
