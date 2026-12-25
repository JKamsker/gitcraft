//! The diff's coverage report got from CI when the user asks (#173 item 8): the artifact is
//! looked for and kept by [`import`], then the gutter is read again, which judges it as it does
//! any report.

use crate::forge::Forge;
use crate::i18n::{message, text};
use crate::insights::coverage::Side;
use crate::insights::coverage::ci_import::{Refusal, Refused, import};
use crate::repo::diff::coverage::Import;
use crate::repo::{DiffKey, RepoTab};

/// So much of an error is shown: it can repeat what the artifact or the forge says.
const MAX_ERROR: usize = 300;

/// Why no report came, in words, and the artifacts it could be in.
pub(super) fn said(refused: Refused) -> Import {
    let Refused { why, artifacts } = refused;
    let named = |id: &str, name: String| message(id, &[("artifact", name.into())]);
    let said = match why {
        Refusal::NoRuns => text("diff-coverage-import-no-runs").to_owned(),
        Refusal::Running => text("diff-coverage-import-running").to_owned(),
        Refusal::NoArtifact if artifacts.is_empty() => {
            text("diff-coverage-import-nothing").to_owned()
        }
        Refusal::NoArtifact => text("diff-coverage-import-no-artifact").to_owned(),
        Refusal::Expired(name) => named("diff-coverage-import-expired", name),
        Refusal::TooBig(name) => named("diff-coverage-import-too-big", name),
        Refusal::NoReport(name) => named("diff-coverage-import-no-report", name),
        Refusal::Unproven(name) => named("diff-coverage-import-unproven", name),
        Refusal::Failed(error) => {
            let words: Vec<&str> = error.split_whitespace().collect();
            let error: String = words.join(" ").chars().take(MAX_ERROR).collect();
            message("diff-coverage-import-failed", &[("error", error.into())])
        }
    };
    Import::Failed { said, artifacts }
}

/// The commit whose lines the diff `key` adds, whose CI runs a report can come from.
pub(super) fn commit_of(key: &DiffKey) -> Option<String> {
    match super::diff_gutter::side_of(key)? {
        Side::Commit(rev) => Some(rev),
        Side::WorkTree | Side::Index => None,
    }
}

impl RepoTab {
    /// Whether CI may have a report of the lines the diff `key` adds.
    pub(in crate::repo) fn may_import_coverage(&self, key: &DiffKey) -> bool {
        commit_of(key).is_some()
            && self
                .ci_project()
                .is_some_and(|p| matches!(p.forge, Forge::GitHub | Forge::GitLab))
    }

    /// Gets the report CI uploaded for the commit the open diff shows, from the artifact
    /// configured, or from `artifact` when one was chosen.
    pub(super) fn import_diff_coverage(&mut self, artifact: Option<String>, ctx: &egui::Context) {
        let Some(rev) = self.diff.as_ref().and_then(|v| commit_of(&v.key)) else {
            return;
        };
        if self.coverage_imports.get(&rev) == Some(&Import::Fetching) {
            return;
        }
        if let Some(pause) = crate::network::refused() {
            self.coverage_import(
                &rev,
                Some(said(Refusal::Failed(pause.why().to_owned()).into())),
            );
            return;
        }
        self.coverage_import(&rev, Some(Import::Fetching));
        let projects = self.ci_projects_for(&rev);
        let (repo, of) = (self.path.clone(), rev.clone());
        // Not the forge's own sender, which drops an answer once the forge's choice changes:
        // this one is of a commit, and is awaited.
        self.then_or(
            ctx,
            false,
            |e| Err(Refusal::Failed(e).into()),
            move || import(&repo, &projects, &of, artifact.as_deref()),
            move |tab, result, _| tab.coverage_import(&rev, result.err().map(said)),
        );
    }

    /// Notes where getting the report of commit `rev` stands: for the diff open, if it is of it
    /// (whichever file it shows), and for those opened later.
    pub(super) fn coverage_import(&mut self, rev: &str, import: Option<Import>) {
        match &import {
            Some(import) => self.coverage_imports.insert(rev.to_owned(), import.clone()),
            None => self.coverage_imports.remove(rev),
        };
        let shown = self.diff.as_ref().and_then(|v| commit_of(&v.key));
        if shown.as_deref() == Some(rev) {
            self.diff_import_changed(import);
        }
    }
}
