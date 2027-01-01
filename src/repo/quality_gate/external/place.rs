//! Where the annotations of a run go in the diff open: on the first line of theirs it shows,
//! or in the list, with why.

use std::collections::BTreeMap;

use super::Run;
use crate::analysis::external::config::Trusted;
use crate::analysis::external::{Annotation, Side};
use crate::repo::diff::annotations::{Compared, Note, Progress, Shown, Why};
use crate::repo::diff::{DiffData, Kind};

/// The lines a diff shows: by their number on each side, what their mark is kept under.
#[derive(Default)]
struct Lines {
    new: BTreeMap<u32, (Side, u32)>,
    old: BTreeMap<u32, (Side, u32)>,
}

impl Lines {
    fn of(data: &DiffData) -> Self {
        let mut lines = Self::default();
        for line in &data.lines {
            match (line.kind, line.old, line.new) {
                (Kind::Add, _, Some(new)) => {
                    lines.new.insert(new, (Side::New, new));
                }
                (Kind::Del, Some(old), _) => {
                    lines.old.insert(old, (Side::Old, old));
                }
                (Kind::Context, old, Some(new)) => {
                    lines.new.insert(new, (Side::New, new));
                    if let Some(old) = old {
                        lines.old.insert(old, (Side::New, new));
                    }
                }
                _ => {}
            }
        }
        lines
    }

    fn first(&self, a: &Annotation) -> Option<(Side, u32)> {
        let side = match a.side {
            Side::New => &self.new,
            Side::Old => &self.old,
        };
        side.range(a.line..=a.end_line).next().map(|(_, at)| *at)
    }
}

/// What the diff `data` of the file `path`, comparing `compared`, shows of `analyzers` and
/// their `run`. Nothing it found is shown when it is of uncommitted changes that are others by
/// now, or may be.
pub(super) fn shown(
    compared: &Compared,
    analyzers: Trusted<'_>,
    run: Option<&Run>,
    path: &str,
    data: &DiffData,
) -> Shown {
    let (revisions, uncommitted) = match compared {
        Compared::Commits(revisions) => (Some(revisions), None),
        Compared::Uncommitted(of, now) => (now.as_ref(), Some(of)),
        _ => (None, None),
    };
    let stale = run.is_some_and(|run| run.outdated);
    let checking = run.is_some_and(|run| run.checking(revisions));
    let mut shown = Shown {
        revisions: revisions.cloned(),
        uncommitted: uncommitted.cloned(),
        stale,
        checking,
        unchecked: run
            .filter(|_| checking)
            .and_then(|run| run.unchecked.clone()),
        analyzers: match run {
            Some(run) => run
                .analyzers
                .iter()
                .map(|(a, progress)| (a.analyzer().name.clone(), progress.clone()))
                .collect(),
            None => analyzers
                .analyzers()
                .map(|a| (a.analyzer().name.clone(), Progress::NotRun))
                .collect(),
        },
        lines: Default::default(),
        listed: Vec::new(),
    };
    if stale || checking {
        return shown;
    }
    let old_path = run
        .and_then(|r| r.prepared.as_ref()?.renamed.get(path))
        .map_or(path, String::as_str);
    let lines = Lines::of(data);
    let mut notes = Vec::new();
    for (analyzer, (_, progress)) in shown.analyzers.iter().enumerate() {
        let Progress::Done(report) = progress else {
            continue;
        };
        for (annotation, a) in report.annotations.iter().enumerate() {
            let here = match a.side {
                Side::New => a.path == path,
                Side::Old => a.path == old_path,
            };
            let at = match (here, lines.first(a)) {
                (false, _) => Err(Why::OtherFile),
                (true, _) if data.textconv.is_some() => Err(Why::Converted),
                (true, Some(at)) => Ok(at),
                (true, None) => Err(Why::NotShown),
            };
            let note = Note {
                analyzer,
                annotation,
            };
            notes.push((a.severity, note, at));
        }
    }
    // Most severe first; else in the analyzers' order, and theirs.
    notes.sort_by_key(|(severity, ..)| *severity);
    for (_, note, at) in notes {
        match at {
            Ok(at) => shown.lines.entry(at).or_default().push(note),
            Err(why) => shown.listed.push((note, why)),
        }
    }
    shown.listed.sort_by_key(|(_, why)| *why == Why::OtherFile);
    shown
}
