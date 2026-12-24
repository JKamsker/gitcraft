//! The diff's coverage report got from CI when the user asks (#173 item 8): the artifact is
//! looked for and kept by [`core`], then the gutter is read again, which judges it as it does
//! any report.

use crate::forge::Forge;
use crate::i18n::{message, text};
use crate::insights::coverage::Side;
use crate::insights::coverage::ci_import::{self as core, Refusal};
use crate::repo::diff::coverage::Import;
use crate::repo::{DiffKey, RepoTab};

/// Why no report came, in words, and the artifacts it could be in.
pub(super) fn said(refusal: Refusal) -> Import {
    let mut artifacts = Vec::new();
    let named = |id: &str, name: String| message(id, &[("artifact", name.into())]);
    let said = match refusal {
        Refusal::NoRuns => text("diff-coverage-import-no-runs").to_owned(),
        Refusal::Running => text("diff-coverage-import-running").to_owned(),
        Refusal::NoArtifact(names) if names.is_empty() => {
            text("diff-coverage-import-nothing").to_owned()
        }
        Refusal::NoArtifact(names) => {
            artifacts = names;
            text("diff-coverage-import-no-artifact").to_owned()
        }
        Refusal::Expired(name) => named("diff-coverage-import-expired", name),
        Refusal::TooBig(name) => named("diff-coverage-import-too-big", name),
        Refusal::NoReport(name) => named("diff-coverage-import-no-report", name),
        Refusal::Failed(error) => {
            message("diff-coverage-import-failed", &[("error", error.into())])
        }
    };
    Import::Failed { said, artifacts }
}

/// The commit whose lines the diff `key` adds, whose CI runs a report can come from.
fn commit_of(key: &DiffKey) -> Option<String> {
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
    /// configured (first configuring `artifact`, when one was chosen).
    pub(super) fn import_diff_coverage(&mut self, artifact: Option<String>, ctx: &egui::Context) {
        let Some(view) = self.diff.as_ref().filter(|v| !v.coverage.importing()) else {
            return;
        };
        let Some(rev) = commit_of(&view.key) else {
            return;
        };
        if let Some(pause) = crate::network::refused() {
            self.coverage_import(&rev, Some(said(Refusal::Failed(pause.why().to_owned()))));
            return;
        }
        self.coverage_import(&rev, Some(Import::Fetching));
        let projects = self.ci_projects_for(&rev);
        let (repo, of) = (self.path.clone(), rev.clone());
        self.forge_then_or(
            ctx,
            |e| Err(Refusal::Failed(e)),
            move || {
                let sha = crate::git::resolve(&repo, &of).map_err(Refusal::Failed)?;
                if let Some(name) = &artifact {
                    core::configure(&repo, name).map_err(Refusal::Failed)?;
                }
                let wanted = core::configured(&repo).map_err(Refusal::Failed)?;
                core::fetch(&core::Live(&repo), &projects, &sha, wanted.as_deref())
            },
            move |tab, result, _| tab.coverage_import(&rev, result.err().map(said)),
        );
    }

    /// Notes where getting the report of commit `rev` stands, if the diff open is still of it
    /// (whichever file it shows).
    fn coverage_import(&mut self, rev: &str, import: Option<Import>) {
        if let Some(view) = self.diff.as_mut()
            && commit_of(&view.key).as_deref() == Some(rev)
        {
            view.coverage.set_import(import);
        }
    }
}
