//! Runs a repository's generators in a snapshot of the index and compares what they write with
//! what is staged (#173 item 11). They run only when the snapshot's own definitions are the
//! ones consented to, so nothing staged in between is ever run. The user's index and files are
//! never written; what the generators wrote is kept as Git objects, to be staged from.

mod compare;
mod consent;
mod definitions;
mod diff;
mod stage;
#[cfg(test)]
mod tests;

use super::{RunStop, StagedKey, command_end, scrub};
use crate::git::KEPT_LINES;
use compare::Outputs;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) use compare::GeneratedFile;
pub use consent::AllowedGenerators;
pub(crate) use consent::{allow_generators, generators_allowed};
pub(crate) use definitions::{
    Definitions, FILE as GENERATORS_FILE, Generator, read as read_generators,
};
pub(crate) use diff::generated_diff;
pub(crate) use stage::tree_with_generated;

/// Every generator of a check together.
const TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// What a generator's run says about the staged files. Only the first two do: after any other
/// outcome it is not known whether they are stale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GeneratorOutcome {
    UpToDate,
    Stale,
    /// It succeeded and nothing differs, but it left these staged outputs alone: it may have
    /// found nothing to do, or not have looked at what changed.
    LeftAlone(Vec<String>),
    /// The shell found no such command.
    MissingTool,
    /// The pinned tool printed another version.
    WrongVersion {
        expected: String,
        found: String,
    },
    /// Its exit code; none when a signal ended it.
    Failed(Option<i32>),
    /// It succeeded, but at these outputs nothing is staged and nothing was written, or only
    /// ignored files.
    NoOutput(Vec<String>),
    Error(String),
}

impl GeneratorOutcome {
    fn compared(&self) -> bool {
        matches!(self, Self::UpToDate | Self::Stale | Self::LeftAlone(_))
    }
}

pub(crate) struct GeneratorReport {
    pub name: String,
    pub outcome: GeneratorOutcome,
    /// The last lines it printed.
    pub lines: Vec<String>,
    pub elapsed: Duration,
    /// The outputs that differ from the staged ones.
    pub files: Vec<GeneratedFile>,
}

pub(crate) struct GeneratorCheck {
    pub key: StagedKey,
    /// The staged tree with what the generators wrote.
    pub generated: String,
    pub reports: Vec<GeneratorReport>,
    /// Why the snapshot couldn't be removed, if it couldn't.
    pub leftover: Option<String>,
}

/// Checks the generators staged in `repo`, which must be the ones of the digest `allowed`.
pub(crate) fn check_generators(
    repo: &Path,
    allowed: &str,
    stop: &RunStop,
) -> Result<GeneratorCheck, String> {
    let checked = super::bounded_run(stop, TIMEOUT, || {
        let (scratch, key) = super::prepare(repo, allowed, stop)?;
        let checked = in_snapshot(&scratch.path, key, allowed, stop);
        // What is left over doesn't make the result another one.
        let removed = scratch.remove_retrying(3, Duration::from_millis(50));
        checked.map(|checked| GeneratorCheck {
            leftover: removed.err().map(|error| scrub(&error)),
            ..checked
        })
    });
    if stop.stopped() {
        return Err(cancelled());
    }
    checked
}

fn in_snapshot(
    root: &Path,
    key: StagedKey,
    allowed: &str,
    stop: &RunStop,
) -> Result<GeneratorCheck, String> {
    let definitions = definitions::read(root)?
        .filter(|d| d.digest == allowed)
        .ok_or_else(|| crate::i18n::text("generators-not-allowed").to_owned())?;
    let mut outputs = Outputs::new(root, &key.tree)?;
    let covered = definitions.covered.iter().cloned().collect();
    let mut reports = Vec::new();
    let mut left: Option<String> = None;
    let mut generators = definitions.generators.iter().peekable();
    while let Some(g) = generators.next() {
        if let Some(problem) = &left {
            reports.push(not_run(g, problem));
            continue;
        }
        let report = report(root, g, &covered, &mut outputs, stop);
        let linked = outputs.relink();
        // What was not run says nothing, so a stopped check has no reports at all.
        if stop.stopped() {
            return Err(cancelled());
        }
        if generators.peek().is_some() {
            let restored = if report.outcome.compared() {
                Ok(())
            } else {
                outputs.restore(&g.outputs)
            };
            let ready = linked
                .and(restored)
                .and_then(|()| outputs.renew(&g.outputs));
            left = ready.err().map(|error| {
                let of = [
                    ("name", g.name.clone().into()),
                    ("error", scrub(&error).into()),
                ];
                crate::i18n::message("generators-left-behind", &of)
            });
        }
        reports.push(report);
    }
    Ok(GeneratorCheck {
        generated: outputs.tree,
        key,
        reports,
        leftover: None,
    })
}

fn not_run(g: &Generator, problem: &str) -> GeneratorReport {
    GeneratorReport {
        name: g.name.clone(),
        outcome: GeneratorOutcome::Error(problem.to_owned()),
        lines: Vec::new(),
        elapsed: Duration::ZERO,
        files: Vec::new(),
    }
}

fn report(
    root: &Path,
    g: &Generator,
    covered: &BTreeSet<String>,
    outputs: &mut Outputs,
    stop: &RunStop,
) -> GeneratorReport {
    let started = Instant::now();
    let mut lines = Vec::new();
    let mut files = Vec::new();
    let outcome = match generate(root, g, (covered, outputs), &mut lines, stop) {
        Err(outcome) => outcome,
        Ok(()) => match outputs.take(&g.outputs) {
            Err(error) => GeneratorOutcome::Error(scrub(&error)),
            Ok(Err(missing)) => GeneratorOutcome::NoOutput(missing),
            Ok(Ok(changed)) if changed.is_empty() => {
                let left = outputs.left_alone(&g.outputs);
                if left.is_empty() {
                    GeneratorOutcome::UpToDate
                } else {
                    GeneratorOutcome::LeftAlone(left)
                }
            }
            Ok(Ok(changed)) => {
                files = changed;
                GeneratorOutcome::Stale
            }
        },
    };
    GeneratorReport {
        name: g.name.clone(),
        outcome,
        lines,
        elapsed: started.elapsed(),
        files,
    }
}

/// Checks the generator's tool, then runs it: what went wrong, if it didn't succeed.
fn generate(
    root: &Path,
    g: &Generator,
    (covered, outputs): (&BTreeSet<String>, &Outputs),
    lines: &mut Vec<String>,
    stop: &RunStop,
) -> Result<(), GeneratorOutcome> {
    let failed = |error: String| GeneratorOutcome::Error(scrub(&error));
    let as_allowed = || match outputs.tampered(covered) {
        Ok(None) => Ok(()),
        Ok(Some(path)) => Err(GeneratorOutcome::Error(crate::i18n::message(
            "generators-tampered",
            &[("path", path.into())],
        ))),
        Err(error) => Err(failed(error)),
    };
    as_allowed()?;
    if let Some(tool) = &g.tool {
        let printed = run(root, &tool.check, lines, stop)?;
        // Without it the command would run in whatever repository is around the snapshot.
        outputs.relink().map_err(failed)?;
        as_allowed()?;
        if !printed
            .iter()
            .any(|line| names_version(line, &tool.version))
        {
            return Err(GeneratorOutcome::WrongVersion {
                expected: tool.version.trim().to_owned(),
                found: (printed.iter().map(|line| line.trim()))
                    .find(|line| !line.is_empty())
                    .unwrap_or("—")
                    .to_owned(),
            });
        }
    }
    outputs.age(&g.outputs).map_err(failed)?;
    run(root, &g.command, lines, stop).map(|_| ())
}

/// Runs `command` in the snapshot: what it printed, also added to `lines`.
fn run(
    root: &Path,
    command: &str,
    lines: &mut Vec<String>,
    stop: &RunStop,
) -> Result<Vec<String>, GeneratorOutcome> {
    if stop.stopped() {
        return Err(GeneratorOutcome::Error(cancelled()));
    }
    let (ended, printed) = super::super::runner::run_command_timed(
        root,
        command,
        &stop.command_stopper(),
        Some(TIMEOUT),
    );
    let printed: Vec<String> = printed.iter().map(|line| scrub(line)).collect();
    lines.extend(printed.iter().cloned());
    lines.drain(..lines.len().saturating_sub(KEPT_LINES));
    let (ended, error) = command_end(ended);
    match (error, ended.code) {
        (Some(error), _) => Err(GeneratorOutcome::Error(error)),
        _ if ended.stopped => Err(GeneratorOutcome::Error(cancelled())),
        (None, Some(0)) => Ok(printed),
        // What POSIX shells exit with when they find no such command.
        (None, Some(127)) => Err(GeneratorOutcome::MissingTool),
        // What Windows has in place of a Python that isn't installed.
        (None, Some(49)) if printed.iter().any(|l| l.contains("Python was not found")) => {
            Err(GeneratorOutcome::MissingTool)
        }
        (None, code) => Err(GeneratorOutcome::Failed(code)),
    }
}

fn cancelled() -> String {
    crate::i18n::text("generators-cancelled").into()
}

/// Whether `line` names `version`, and not one it is only a part of (`5.1` in `25.1` or
/// `5.10`).
fn names_version(line: &str, version: &str) -> bool {
    let version = version.trim();
    line.match_indices(version).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let mut after = line[at + version.len()..].chars();
        let next = after.next();
        let more = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        !more(before)
            && before != Some('.')
            && !more(next)
            && !(next == Some('.') && more(after.next()))
    })
}

/// Whether the index and environment are still the ones `check` ran on.
pub(crate) fn generators_current(repo: &Path, allowed: &str, key: &StagedKey) -> bool {
    super::staged_fingerprint(repo, allowed).is_ok_and(|now| now == key.fingerprint)
}
