//! The diff's SonarQube findings gutter, worked out (#203 slice 3): which findings may be shown
//! (only those of an analysis the quality gate verified to be of the commit checked out, the
//! rule that allows "Passed"), then, in the background, where they go in the diff open
//! ([`place`]), handed to the diff (`repo::diff::findings`) as marks it only paints.
//!
//! Findings are placed on any line of the changed file ([`Scope::ChangedFiles`]) and marked
//! where the diff shows that line: on an added or removed line, or on an unchanged line shown
//! as context. One the diff folds away is listed instead.
//!
//! The diff's changes are read with renames followed (`git diff -M`), as the diff itself is,
//! and without copy detection (`-C`): a copy then reads as an added file, every line of which
//! is changed, so a finding of the copy is placed exactly as with `-C`, while a finding of
//! its source is never moved onto the copy either way. `-C` would only make git compare every
//! changed file with every other for nothing.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use super::new_code::{Shown, shown};
use super::{Badge, RepoTab};
use crate::analysis::findings::{Finding, Report};
use crate::analysis::gate::Analysis;
use crate::analysis::positions::{
    Placement, Reason, Revisions, Scope, Side, Spot, normalize, place,
};
use crate::git::Area;
use crate::git::changed_lines::{self, FileHunks};
use crate::repo::DiffKey;
use crate::repo::diff::findings::{FindingsAct, Gutter, Stale, Status, Why};
use crate::repo::diff::{DiffData, Kind};

/// The lines the diff shows: added and unchanged ones by their new number, removed ones by
/// their old number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Changed {
    added: HashSet<u32>,
    removed: HashSet<u32>,
    context: HashSet<u32>,
}

impl Changed {
    pub(super) fn of(data: &DiffData) -> Self {
        let mut changed = Self::default();
        for line in &data.lines {
            match (line.kind, line.old, line.new) {
                (Kind::Add, _, Some(n)) => {
                    changed.added.insert(n);
                }
                (Kind::Del, Some(n), _) => {
                    changed.removed.insert(n);
                }
                (Kind::Context, _, Some(n)) => {
                    changed.context.insert(n);
                }
                _ => {}
            }
        }
        changed
    }

    /// Whether the diff shows `line` of `side`, as changed (`changed`) or as context.
    fn shows(&self, side: Side, line: u32, changed: bool) -> bool {
        match (side, changed) {
            (Side::New, true) => self.added.contains(&line),
            (Side::New, false) => self.context.contains(&line),
            (Side::Old, _) => self.removed.contains(&line),
        }
    }
}

/// What the overlay may show: the findings to place, of which project and analysis, or the
/// status to show instead.
type Input = Result<(Arc<Report>, String, Analysis), Status>;

/// What a finding is in the gutter.
enum Mark {
    Line(Side, u32),
    Listed(Why),
}

/// Whether `finding` is about the changed file `entry` (its path either side of a rename),
/// named `path` in the diff open.
fn concerns(finding: &Finding, project: &str, path: &str, entry: Option<&FileHunks>) -> bool {
    let Some(reported) = finding.path.as_deref() else {
        return false;
    };
    let normal = normalize(reported, project);
    let names = [Some(path), entry.and_then(|e| e.old_path.as_deref())];
    names
        .iter()
        .flatten()
        .any(|name| reported == *name || normal == *name)
}

/// The gutter of the file `path` of `diff`: the findings placed on it (marked when the diff
/// shows their line), and those about it that have no line shown, each with why.
pub(super) fn gutter_of(
    (findings, project, analyzed): (&[Finding], &str, &str),
    placement: &Placement,
    diff: &[FileHunks],
    path: &str,
    changed: &Changed,
) -> Option<Gutter> {
    let side = placement.side?;
    let file = diff.iter().position(|f| f.path == path);
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    for placed in file.into_iter().flat_map(|f| placement.in_file(f)) {
        let mark = match placed.spot {
            Spot::File => Mark::Listed(Why::WholeFile),
            Spot::Line {
                side,
                line,
                changed: edited,
            } if changed.shows(side, line, edited) => Mark::Line(side, line),
            // A changed line the diff doesn't show as changed (whitespace hidden…).
            Spot::Line { changed: true, .. } => Mark::Listed(Why::Hidden),
            // An unchanged line folded away.
            Spot::Line { .. } => Mark::Listed(Why::Unplaced(Reason::OutsideChanges)),
        };
        marks.push((placed.finding, mark));
    }
    let entry = file.map(|f| &diff[f]);
    for unplaced in &placement.unplaced {
        if findings
            .get(unplaced.finding)
            .is_some_and(|f| concerns(f, project, path, entry))
        {
            marks.push((
                unplaced.finding,
                Mark::Listed(Why::Unplaced(unplaced.reason)),
            ));
        }
    }
    // In the report's order: most severe first.
    marks.sort_by_key(|(index, _)| *index);
    let mut gutter = Gutter {
        analyzed: analyzed.to_owned(),
        project: project.to_owned(),
        side,
        findings: Vec::with_capacity(marks.len()),
        lines: HashMap::new(),
        listed: Vec::new(),
    };
    for (index, mark) in marks {
        let Some(finding) = findings.get(index) else {
            continue;
        };
        let at = gutter.findings.len();
        gutter.findings.push(finding.clone());
        match mark {
            Mark::Line(side, line) => gutter.lines.entry((side, line)).or_default().push(at),
            Mark::Listed(why) => gutter.listed.push((at, why)),
        }
    }
    Some(gutter)
}

/// The revisions a diff compares (as full object ids; `None` for no commit) and the files it
/// changes.
type Compared = ((Option<String>, Option<String>), Vec<FileHunks>);

/// What the diff `key` compares.
fn compare(repo: &Path, key: &DiffKey) -> Result<Compared, String> {
    Ok(match key {
        DiffKey::Commit { hash, .. } => {
            let new = crate::git::resolve(repo, hash)?;
            let (old, diff) = changed_lines::of_commit(repo, &new)?;
            ((old, Some(new)), diff)
        }
        DiffKey::Range { from, to, .. } => {
            let old = crate::git::resolve(repo, from)?;
            let new = to
                .as_deref()
                .map(|to| crate::git::resolve(repo, to))
                .transpose()?;
            let diff = changed_lines::read(repo, &old, new.as_deref(), &[])?;
            ((Some(old), new), diff)
        }
        // HEAD against the index.
        DiffKey::Work(file) if file.area == Area::Staged => {
            let old = crate::git::resolve(repo, "HEAD")?;
            let diff = changed_lines::read_staged(repo, &old, &[])?;
            ((Some(old), None), diff)
        }
        // The index against the working tree, a new file, a conflict, a merge's resolution:
        // no commit to compare the analysis with.
        _ => ((None, None), Vec::new()),
    })
}

/// Places `findings` in the diff `key` of `repo`: the gutter of its file, or why none.
fn read(
    repo: &Path,
    key: &DiffKey,
    (findings, project, analysis): (&[Finding], &str, &Analysis),
    changed: &Changed,
) -> Result<Status, String> {
    let ((old, new), diff) = compare(repo, key)?;
    let revisions = Revisions {
        old: old.as_deref(),
        new: new.as_deref(),
    };
    let placement = place(
        findings,
        project,
        analysis,
        &diff,
        revisions,
        Scope::ChangedFiles,
    );
    let analyzed = analysis.revision.as_deref().unwrap_or_default();
    Ok(
        match gutter_of(
            (findings, project, analyzed),
            &placement,
            &diff,
            key.path(),
            changed,
        ) {
            Some(gutter) => Status::Shown(Arc::new(gutter)),
            None if old.is_none() && new.is_none() => Status::Stale(Stale::NoCommit),
            None => Status::Stale(Stale::OtherCommit(analyzed.to_owned())),
        },
    )
}

impl RepoTab {
    /// Turns the diff's findings marks on or off, or works them out for the diff open.
    pub(in crate::repo) fn diff_findings(&mut self, act: FindingsAct, ctx: &egui::Context) {
        match act {
            FindingsAct::Toggle => self.toggle_diff_findings(ctx),
            FindingsAct::Load => self.load_diff_findings(ctx),
        }
    }

    /// The findings the overlay may show now, by the quality gate's verdict for HEAD and the
    /// answer behind it (the popup's own rule), or what it shows instead.
    fn findings_input(&self, ctx: &egui::Context) -> Input {
        let Some(badge) = self.quality_gate_badge(ctx) else {
            return Err(Status::Unavailable);
        };
        let answer = self
            .gate_context(ctx)
            .ok()
            .and_then(|(_, query, connection)| self.quality_gate.current(&query, &connection));
        let analysis = answer
            .and_then(|a| a.result.as_ref().ok())
            .and_then(|o| o.analysis.clone());
        match (shown(&badge, answer), answer, analysis) {
            (Shown::Verified(report), Some(answer), Some(analysis)) => {
                Ok((Arc::clone(report), answer.query.project.clone(), analysis))
            }
            (Shown::Stale, ..) => Err(Status::Stale(Stale::Gate)),
            (Shown::Changed, ..) => Err(Status::Stale(Stale::Changed)),
            (Shown::Failed(failure), ..) => Err(Status::Failed(failure.text())),
            _ => Err(match badge {
                Badge::Checking => Status::Checking,
                Badge::Failed(failure) => Status::Failed(failure.text()),
                _ => Status::Unavailable,
            }),
        }
    }

    /// Works out the marks of the diff open: at once when there is nothing to place, else in
    /// the background.
    fn load_diff_findings(&mut self, ctx: &egui::Context) {
        let input = self.findings_input(ctx);
        let head = self.refs.head.clone();
        let repo = self.path.clone();
        let Some(view) = self.diff.as_mut() else {
            return;
        };
        let Some(Ok(data)) = &view.data else {
            return;
        };
        let (reading, source, changed) = (view.data_request, data.source, Changed::of(data));
        let (report, project, analysis) = match input {
            Ok(found) => found,
            Err(status) => {
                view.findings.settle(reading, source, &head, status);
                return;
            }
        };
        let ticket = view.findings.begin(reading, source, &head);
        let key = view.key.clone();
        self.then(
            ctx,
            {
                let key = key.clone();
                move || {
                    let input = (report.findings.as_slice(), project.as_str(), &analysis);
                    crate::git::offline(|| read(&repo, &key, input, &changed))
                }
            },
            move |tab, result, _| {
                if let Some(view) = tab.diff.as_mut()
                    && view.key == key
                {
                    view.findings.accept(ticket, result);
                }
            },
        );
    }

    /// The quality gate's answer changed: the diff's marks are worked out again.
    pub(super) fn gate_answer_changed(&mut self) {
        if let Some(view) = self.diff.as_mut() {
            view.findings.forget();
        }
    }

    /// The checkout is of another branch, pull request or project now: the marks go at once.
    pub(super) fn gate_target_changed(&mut self) {
        if let Some(view) = self.diff.as_mut() {
            view.findings = crate::repo::diff::findings::Overlay::default();
        }
    }
}

#[cfg(test)]
#[path = "overlay_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "overlay_view_tests.rs"]
mod view_tests;
