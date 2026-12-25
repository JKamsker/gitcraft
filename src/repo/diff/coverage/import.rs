//! Getting the coverage report CI uploaded for the commit shown: what the banner over the diff
//! offers, and says while it is fetched or when it couldn't be. The fetching itself is
//! `repo::insights::coverage`'s; nothing is fetched before the user asks.

use egui::{RichText, Ui};

use super::{CoverageAct, Overlay, Trust};
use crate::repo::diff::DiffAct;
use crate::repo::{Action, RepoTab};

/// Where getting the report from CI stands; nothing of it when it wasn't asked for, or came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Import {
    Fetching,
    Failed {
        said: String,
        /// The artifacts of the commit's runs, when none was the coverage report's: one can be
        /// chosen to be it.
        artifacts: Vec<String>,
    },
}

impl Import {
    pub(in crate::repo) fn fetching(&self) -> bool {
        *self == Self::Fetching
    }
}

impl Overlay {
    /// Notes where getting the report of the commit shown stands; once it ended, the
    /// report is read again: one that can't be shown to be of the commit may have come.
    pub(in crate::repo) fn set_import(&mut self, import: Option<Import>) {
        if import != Some(Import::Fetching) {
            self.asked = None;
        }
        self.import = import;
    }

    /// Shows where getting it stands, begun from another file's diff maybe.
    pub(in crate::repo) fn show_import(&mut self, import: Option<Import>) {
        self.import = import;
    }

    #[cfg(test)]
    pub(in crate::repo) fn importing(&self) -> bool {
        self.import == Some(Import::Fetching)
    }

    /// Whether CI is worth asking: what is here can't be shown to be of the commit.
    fn lacks_report(&self) -> bool {
        match &self.gutter {
            Some(Ok(Some(g))) => {
                !self.pending && !matches!(g.trust, Trust::Current | Trust::StagedTree(_))
            }
            Some(Ok(None) | Err(_)) => true,
            None => false,
        }
    }
}

impl RepoTab {
    /// Getting the report of the commit the open diff shows began, or ended.
    pub(in crate::repo) fn diff_import_changed(&mut self, import: Option<Import>) {
        if let Some(view) = &mut self.diff {
            view.coverage.set_import(import);
        }
    }
}

fn import(ui: &mut Ui, id: &'static str, artifact: Option<String>, acts: &mut Vec<Action>) {
    let b = ui
        .small_button(crate::i18n::text(id))
        .on_hover_text(crate::i18n::text("diff-coverage-import-tip"));
    if b.clicked() {
        acts.push(Action::Diff(DiffAct::Coverage(CoverageAct::Import(
            artifact,
        ))));
    }
}

/// The part of the banner about CI, after what it says of the report here: nothing unless CI
/// is worth asking.
pub(super) fn offer(ui: &mut Ui, overlay: &Overlay, acts: &mut Vec<Action>) {
    if !overlay.lacks_report() {
        return;
    }
    match &overlay.import {
        None => import(ui, "diff-coverage-import", None, acts),
        Some(Import::Fetching) => {
            ui.add(crate::spinner::Spinner::new().size(10.0));
            ui.label(RichText::new(crate::i18n::text("diff-coverage-importing")).small());
        }
        Some(Import::Failed { said, artifacts }) => {
            ui.label(RichText::new(said).small());
            import(ui, "diff-coverage-import-again", None, acts);
            if !artifacts.is_empty() {
                ui.menu_button(
                    RichText::new(crate::i18n::text("diff-coverage-import-choose")).small(),
                    |ui| {
                        for name in artifacts {
                            if ui.button(name).clicked() {
                                acts.push(Action::Diff(DiffAct::Coverage(CoverageAct::Import(
                                    Some(name.clone()),
                                ))));
                                ui.close();
                            }
                        }
                    },
                )
                .response
                .on_hover_text(crate::i18n::text("diff-coverage-import-choose-tip"));
            }
        }
    }
}
