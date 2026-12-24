//! Coverage reports taken from what CI uploaded (#173 item 8): the artifact of a run of the
//! commit shown, downloaded once when the user asks and kept in gitcraft's data folder.
//!
//! What such a report is of is judged as strictly as a report here is. A `.sha` file beside it
//! in the artifact says which commit was tested, and wins. Without one, a run started by a
//! push, a merge queue, a release, a schedule or by hand checked out the commit the forge lists
//! it under, so the report is taken for that commit's (inferred). A pull request's run tests the merge with the base
//! branch, whose lines need not be the commit's: its report says nothing without a `.sha`.
//! Nor does any whose `.sha` can't be read, or of a run started by anything else.

mod archive;
mod located;
pub(super) mod store;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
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
    /// What started the run, as the forge calls it.
    pub event: String,
    /// The run checked out `sha` itself, as far as that tells.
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
    /// The files of the commit that something else in the artifact may be about too: what the
    /// reports say of them isn't all there is.
    pub doubtful: BTreeSet<String>,
    /// The hash of the reports: the same run can upload others when it is run again.
    pub digest: String,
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
        let unsaid = self.recorded.is_none() && !self.unusable;
        unsaid && !self.direct && self.event == "pull_request"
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
        let tested = if self.of_merge() {
            "tested a pull request merged into its base".to_owned()
        } else {
            let event: String = self.event.chars().take(40).collect();
            format!("was started by {event:?}, which doesn't tell the commit tested")
        };
        Freshness {
            evidence: Evidence::Unknown,
            said: format!(
                "CI run {} {tested}, and its artifact has no .sha recording the commit",
                self.run
            ),
            stale: None,
        }
    }
}

/// No report was imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub why: Refusal,
    /// The commit's other artifacts, which the report could be in.
    pub artifacts: Vec<String>,
}

impl From<Refusal> for Refused {
    fn from(why: Refusal) -> Self {
        Self {
            why,
            artifacts: Vec::new(),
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
    /// No artifact is the configured one, or looks like coverage.
    NoArtifact,
    /// The forge deleted the artifact (its retention ended).
    Expired(String),
    /// The artifact is bigger than [`MAX_ARCHIVE`].
    TooBig(String),
    /// The artifact holds no report that can be read and is about files of the commit.
    NoReport(String),
    /// The artifact's report was taken, but nothing shows it to be of the commit, and it could be
    /// another artifact that is the one.
    Unproven(String),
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
/// from the artifact configured, or from `artifact` when one was chosen, and keeps it, for the
/// readings of the commit's coverage to come. One chosen is configured once it gave a report
/// that is of the commit.
pub fn import(
    repo: &Path,
    projects: &[Project],
    rev: &str,
    artifact: Option<&str>,
) -> Result<(), Refused> {
    let sha = git::resolve(repo, rev).map_err(Refusal::Failed)?;
    let wanted = match artifact {
        Some(name) => Some(name.to_owned()),
        None => configured(repo).map_err(Refusal::Failed)?,
    };
    let files = git::run(
        Some(repo),
        &["ls-tree", "-r", "-z", "--name-only", "--full-tree", &sha],
    )
    .map_err(Refusal::Failed)?;
    let files: Vec<String> = files.split_terminator('\0').map(str::to_owned).collect();
    let found = find(&Live(repo), projects, (&sha, &files), wanted.as_deref())?;
    settle(repo, found, artifact).map(|_| ())
}

/// Keeps the report `found` for `repo`, and the choice of the artifact named `chosen`, when it
/// gave a report that is of the commit. The choice first: once the report is kept, nothing
/// would offer it again.
fn settle(repo: &Path, found: Found, chosen: Option<&str>) -> Result<Import, Refused> {
    let import = found.import;
    let proven = import.freshness(&import.sha).evidence != Evidence::Unknown;
    if let Some(name) = chosen.filter(|_| proven) {
        configure(repo, name).map_err(Refusal::Failed)?;
    }
    store::keep(repo, &import, &found.reports).map_err(Refusal::Failed)?;
    if !proven && found.others.iter().any(|o| *o != import.artifact) {
        return Err(Refused {
            why: Refusal::Unproven(import.artifact),
            artifacts: found.others,
        });
    }
    Ok(import)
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
            // Of a merge queue it is the commit that becomes the branch's.
            "push" | "schedule" | "workflow_dispatch" | "merge_group" | "release"
        )
}

/// A report CI made.
struct Found {
    import: Import,
    reports: Vec<archive::Entry>,
    /// The commit's artifacts that weren't looked into.
    others: Vec<String>,
}

/// Finds the coverage report CI made for commit `sha` (whose files are `files`) in the runs of
/// `projects`. A report that is shown to be of the commit is taken before one that isn't.
fn find(
    builds: &dyn Builds,
    projects: &[Project],
    (sha, files): (&str, &[String]),
    wanted: Option<&str>,
) -> Result<Found, Refused> {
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
        return Err(failed.unwrap_or(Refusal::NoRuns).into());
    }
    let running = runs.iter().any(|(_, r)| r.state == CheckState::Running);
    // Those whose report can be taken without a `.sha` first; else the forge's order (newest).
    runs.sort_by_key(|(project, run)| !is_direct(project, run));
    let mut others = Vec::new();
    let mut downloads = 0;
    let mut unmatched = None;
    for (project, run) in runs.iter().take(MAX_RUNS) {
        let artifacts = match builds.artifacts(project, run.id) {
            Ok(artifacts) => artifacts,
            Err(e) => {
                failed = failed.or(Some(Refusal::Failed(e)));
                continue;
            }
        };
        for artifact in artifacts {
            if !is_coverage(&artifact.name, wanted) || downloads == MAX_DOWNLOADS {
                if !others.contains(&artifact.name) {
                    others.push(artifact.name);
                }
                continue;
            }
            match read(
                builds,
                (project, run),
                &artifact,
                (sha, &files),
                &mut downloads,
            ) {
                Ok((import, reports)) if import.freshness(sha).evidence != Evidence::Unknown => {
                    return Ok(Found {
                        import,
                        reports,
                        others,
                    });
                }
                Ok(found) => unmatched = unmatched.or(Some(found)),
                Err(refusal) => failed = failed.or(Some(refusal)),
            }
        }
    }
    if let Some((import, reports)) = unmatched {
        return Ok(Found {
            import,
            reports,
            others,
        });
    }
    Err(Refused {
        why: failed.unwrap_or(if running {
            Refusal::Running
        } else {
            Refusal::NoArtifact
        }),
        artifacts: others,
    })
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
        return Err(Refusal::Expired(name));
    }
    if artifact.size.is_some_and(|s| s > MAX_ARCHIVE as u64) {
        return Err(Refusal::TooBig(name));
    }
    *downloads += 1;
    let bytes = builds.archive(project, artifact).map_err(Refusal::Failed)?;
    let unpacked =
        archive::reports(&bytes, sha).map_err(|e| Refusal::Failed(format!("{name}: {e}")))?;
    if unpacked.reports.is_empty() {
        return Err(Refusal::NoReport(name));
    }
    // A copy would count each run twice; the same text of another package isn't one.
    let mut reports = Vec::<(archive::Entry, located::Located)>::new();
    for entry in unpacked.reports {
        let Ok(report) = parse(&entry.name, &entry.text) else {
            continue;
        };
        let located = located::located(&report, &entry.name, files);
        let copy = |(e, l): &(archive::Entry, _)| e.text == entry.text && *l == located;
        if !reports.iter().any(copy) {
            reports.push((entry, located));
        }
    }
    let (reports, located): (Vec<_>, Vec<_>) = reports.into_iter().unzip();
    let doubtful: BTreeSet<String> = located.iter().flat_map(|l| &l.doubtful).cloned().collect();
    let mut told = located.iter().flat_map(|l| l.files.values());
    if told.all(|path| doubtful.contains(path)) {
        return Err(Refusal::NoReport(name));
    }
    let import = Import {
        sha: sha.to_ascii_lowercase(),
        run: run.id,
        url: run.url.clone(),
        event: run.event.clone(),
        direct: is_direct(project, run),
        artifact: name,
        recorded: unpacked.recorded,
        unusable: unpacked.unusable,
        doubtful,
        digest: store::digest(&reports),
        files: located.into_iter().map(|l| l.files).collect(),
        reports: reports.iter().map(|r| r.name.clone()).collect(),
    };
    Ok((import, reports))
}
