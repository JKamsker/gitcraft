//! Coverage reports taken from what CI uploaded (#173 item 8): the artifact of a run of the
//! commit shown, downloaded once when the user asks and kept in gitcraft's data folder.
//!
//! What such a report is of is judged as strictly as a report here is. A `.sha` file beside it
//! in the artifact says which commit was tested, and wins. Without one, a run started by a
//! push, a schedule or by hand checked out the commit the forge lists it under, so the report
//! is taken for that commit's (inferred). A pull request's run tests the merge with the base
//! branch, whose lines need not be the commit's: its report says nothing without a `.sha`.
//! Nor does any whose `.sha` can't be read.

mod archive;
mod located;
pub(super) mod store;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Evidence, Format, Freshness, judge, parse};
use crate::ci::deployments::{self, Artifact};
use crate::ci::{self, CheckState, Project, Run};
use crate::forge::Forge;
use crate::git;

/// The repository's git config key naming the artifact that holds the coverage report.
const ARTIFACT_KEY: &str = "gitcraft.coverageArtifact";
/// Bigger archives aren't downloaded.
const MAX_ARCHIVE: usize = 64 << 20;
/// At most so many runs of a commit are looked through.
const MAX_RUNS: usize = 10;
/// At most so many archives are downloaded for one import.
const MAX_DOWNLOADS: usize = 4;

/// Where an imported report came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Import {
    /// The commit the forge lists the run under.
    pub sha: String,
    pub run: u64,
    pub url: String,
    /// The run checked out `sha` itself, as far as what started it tells.
    pub direct: bool,
    pub artifact: String,
    /// The commit the artifact's own `.sha` records, if it has one.
    pub recorded: Option<String>,
    /// The artifact has a `.sha` that names no commit.
    pub unusable: bool,
    /// The reports' names in the archive.
    pub reports: Vec<String>,
    /// For each report, the file of the commit each name in it is ([`located`]).
    pub files: Vec<BTreeMap<String, String>>,
}

impl Import {
    fn format(&self) -> Format {
        match self.reports.first() {
            Some(name) if name.to_ascii_lowercase().ends_with(".xml") => Format::Cobertura,
            _ => Format::Lcov,
        }
    }

    /// The commit it was measured at, when that is known.
    pub fn revision(&self) -> Option<&str> {
        let direct = self.direct && !self.unusable;
        self.recorded
            .as_deref()
            .or(direct.then_some(self.sha.as_str()))
    }

    /// Nothing says it is of the commit, since a pull request's run tests the merge.
    pub fn of_merge(&self) -> bool {
        self.recorded.is_none() && !self.unusable && !self.direct
    }

    /// What it is called where a report's path is shown.
    pub fn label(&self) -> String {
        match self.reports.as_slice() {
            [one] => format!("CI run {}: {}/{one}", self.run, self.artifact),
            many => format!("CI run {}: {} ({})", self.run, self.artifact, many.len()),
        }
    }

    /// How far it can be trusted for the lines of commit `sha`.
    pub fn freshness(&self, sha: &str) -> Freshness {
        let short = |id: &str| id.chars().take(8).collect::<String>();
        if let Some(recorded) = &self.recorded {
            let ask = super::Ask::Commit(sha.to_owned());
            return judge(Some(recorded), &ask, sha, None, 0, None);
        }
        if self.unusable {
            return Freshness {
                evidence: Evidence::Unknown,
                said: format!(
                    "a .sha in the artifact of CI run {} doesn't name the commit tested",
                    self.run
                ),
                stale: None,
            };
        }
        if self.direct {
            return Freshness {
                evidence: Evidence::Inferred,
                said: format!(
                    "CI run {} was started for {}, and its artifact has no .sha that says otherwise",
                    self.run,
                    short(sha)
                ),
                stale: None,
            };
        }
        Freshness {
            evidence: Evidence::Unknown,
            said: format!(
                "CI run {} tested a pull request merged into its base, and its artifact has no \
                 .sha recording the commit",
                self.run
            ),
            stale: None,
        }
    }
}

/// Why no report was imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The commit has no run on the forge.
    NoRuns,
    /// Its runs haven't finished, and none has uploaded a report yet.
    Running,
    /// No artifact is the configured one, or looks like coverage: the names there are.
    NoArtifact(Vec<String>),
    /// The forge deleted the artifact (its retention ended). With the other artifacts there
    /// are, as below.
    Expired(String, Vec<String>),
    /// The artifact is bigger than [`MAX_ARCHIVE`].
    TooBig(String, Vec<String>),
    /// The artifact holds no report that can be read.
    NoReport(String, Vec<String>),
    /// The forge's tool, or keeping the report, failed.
    Failed(String),
}

/// The forge's side of an import.
trait Builds {
    fn runs(&self, project: &Project, sha: &str) -> Result<Vec<Run>, String>;
    fn artifacts(&self, project: &Project, run: u64) -> Result<Vec<Artifact>, String>;
    fn archive(&self, project: &Project, artifact: &Artifact) -> Result<Vec<u8>, String>;
}

/// The forge asked through its own tool, for the repository at this path.
struct Live<'a>(&'a Path);

impl Builds for Live<'_> {
    fn runs(&self, project: &Project, sha: &str) -> Result<Vec<Run>, String> {
        online()?;
        ci::runs(self.0, project, sha)
    }
    fn artifacts(&self, project: &Project, run: u64) -> Result<Vec<Artifact>, String> {
        online()?;
        deployments::artifacts(self.0, project, run)
    }
    fn archive(&self, project: &Project, artifact: &Artifact) -> Result<Vec<u8>, String> {
        online()?;
        deployments::artifact_archive(self.0, project, artifact, MAX_ARCHIVE)
    }
}

/// Offline mode may have been turned on since the import began.
fn online() -> Result<(), String> {
    match crate::network::refused() {
        Some(pause) => Err(pause.why().to_owned()),
        None => Ok(()),
    }
}

/// Gets the coverage report CI made for the commit `rev` of `repo` in the runs of `projects`,
/// from the artifact configured (first configuring `artifact`, when one was chosen), and keeps
/// it, for the readings of the commit's coverage to come.
pub fn import(
    repo: &Path,
    projects: &[Project],
    rev: &str,
    artifact: Option<&str>,
) -> Result<(), Refusal> {
    let sha = git::resolve(repo, rev).map_err(Refusal::Failed)?;
    if let Some(name) = artifact {
        configure(repo, name).map_err(Refusal::Failed)?;
    }
    let wanted = configured(repo).map_err(Refusal::Failed)?;
    let files = git::run(
        Some(repo),
        &["ls-tree", "-r", "-z", "--name-only", "--full-tree", &sha],
    )
    .map_err(Refusal::Failed)?;
    let files: Vec<String> = files.split_terminator('\0').map(str::to_owned).collect();
    fetch(&Live(repo), projects, (&sha, &files), wanted.as_deref()).map(|_| ())
}

/// The artifact configured for the repository, if one is.
fn configured(repo: &Path) -> Result<Option<String>, String> {
    let out = git::run_ok_codes(Some(repo), &["config", "--get", ARTIFACT_KEY], &[0, 1])?;
    Ok(Some(out.trim().to_owned()).filter(|n| !n.is_empty()))
}

/// Configures the artifact named `name`, in the repository's own config.
fn configure(repo: &Path, name: &str) -> Result<(), String> {
    git::run(Some(repo), &["config", "--local", ARTIFACT_KEY, name]).map(|_| ())
}

/// Whether the artifact `name` is the one `wanted`, or without one looks like coverage.
/// (GitLab's are named `job: file`; the job alone names it too.)
fn is_coverage(name: &str, wanted: Option<&str>) -> bool {
    match wanted {
        Some(w) => name == w || name.split_once(": ").is_some_and(|(job, _)| job == w),
        None => {
            let name = name.to_ascii_lowercase();
            ["coverage", "lcov", "cobertura"]
                .iter()
                .any(|word| name.contains(word))
        }
    }
}

/// Whether what started `run` made it check out the commit it is listed under.
fn is_direct(project: &Project, run: &Run) -> bool {
    // A GitLab pipeline is listed under the commit it checks out, whatever started it.
    project.forge == Forge::GitLab
        || matches!(
            run.event.as_str(),
            "push" | "schedule" | "workflow_dispatch"
        )
}

/// Finds the coverage report CI made for commit `sha` (whose files are `files`) in the runs of
/// `projects`, and keeps it. A report that is shown to be of the commit is taken before one that isn't.
fn fetch(
    builds: &dyn Builds,
    projects: &[Project],
    (sha, files): (&str, &[String]),
    wanted: Option<&str>,
) -> Result<Import, Refusal> {
    let files = located::Tracked::new(files);
    let mut failed = None;
    let mut runs: Vec<(&Project, Run)> = Vec::new();
    for project in projects {
        match builds.runs(project, sha) {
            Ok(found) => runs.extend(found.into_iter().map(|r| (project, r))),
            Err(e) => failed = failed.or(Some(Refusal::Failed(e))),
        }
    }
    if runs.is_empty() {
        return Err(failed.unwrap_or(Refusal::NoRuns));
    }
    let running = runs.iter().any(|(_, r)| r.state == CheckState::Running);
    // Those whose report can be taken without a `.sha` first; else the forge's order (newest).
    runs.sort_by_key(|(project, run)| !is_direct(project, run));
    let mut names = Vec::new();
    let mut downloads = 0;
    let mut unmatched = None;
    'runs: for (project, run) in runs.iter().take(MAX_RUNS) {
        let artifacts = match builds.artifacts(project, run.id) {
            Ok(artifacts) => artifacts,
            Err(e) => {
                failed = failed.or(Some(Refusal::Failed(e)));
                continue;
            }
        };
        for artifact in artifacts {
            if !is_coverage(&artifact.name, wanted) {
                if !names.contains(&artifact.name) {
                    names.push(artifact.name);
                }
                continue;
            }
            if downloads == MAX_DOWNLOADS {
                break 'runs;
            }
            match read(
                builds,
                (project, run),
                &artifact,
                (sha, &files),
                &mut downloads,
            ) {
                Ok((import, reports)) if import.freshness(sha).evidence != Evidence::Unknown => {
                    return keep(import, &reports);
                }
                Ok(found) => unmatched = unmatched.or(Some(found)),
                Err(refusal) => failed = failed.or(Some(refusal)),
            }
        }
    }
    if let Some((import, reports)) = unmatched {
        return keep(import, &reports);
    }
    Err(match failed {
        Some(Refusal::Expired(name, _)) => Refusal::Expired(name, names),
        Some(Refusal::TooBig(name, _)) => Refusal::TooBig(name, names),
        Some(Refusal::NoReport(name, _)) => Refusal::NoReport(name, names),
        Some(refusal) => refusal,
        None if running => Refusal::Running,
        None => Refusal::NoArtifact(names),
    })
}

fn keep(import: Import, reports: &[archive::Entry]) -> Result<Import, Refusal> {
    store::keep(&import, reports).map_err(Refusal::Failed)?;
    Ok(import)
}

/// Downloads `artifact` and reads the reports in it.
fn read(
    builds: &dyn Builds,
    (project, run): (&Project, &Run),
    artifact: &Artifact,
    (sha, files): (&str, &located::Tracked<'_>),
    downloads: &mut usize,
) -> Result<(Import, Vec<archive::Entry>), Refusal> {
    let name = artifact.name.clone();
    if artifact.expired {
        return Err(Refusal::Expired(name, Vec::new()));
    }
    if artifact.size.is_some_and(|s| s > MAX_ARCHIVE as u64) {
        return Err(Refusal::TooBig(name, Vec::new()));
    }
    *downloads += 1;
    let bytes = builds.archive(project, artifact).map_err(Refusal::Failed)?;
    let unpacked =
        archive::reports(&bytes, sha).map_err(|e| Refusal::Failed(format!("{name}: {e}")))?;
    if unpacked.reports.is_empty() {
        return Err(Refusal::NoReport(name, Vec::new()));
    }
    let import = Import {
        sha: sha.to_ascii_lowercase(),
        run: run.id,
        url: run.url.clone(),
        direct: is_direct(project, run),
        artifact: name,
        recorded: unpacked.recorded,
        unusable: unpacked.unusable,
        files: unpacked
            .reports
            .iter()
            .map(|r| {
                parse(&r.name, &r.text).map_or_else(
                    |_| BTreeMap::new(),
                    |report| located::located(&report, &r.name, files),
                )
            })
            .collect(),
        reports: unpacked.reports.iter().map(|r| r.name.clone()).collect(),
    };
    Ok((import, unpacked.reports))
}
