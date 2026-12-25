//! Where the findings of an analysis go in a diff (issue #203, slice 3): pure placement, no UI.
//!
//! A finding names a file of the analyzed commit and a line of it. The diff shown compares two
//! revisions; the analysis must be of one of them, or none of its findings is placed. Of the
//! new revision (a pull request's head, the commit shown), a finding's path and line are
//! already new-side ones. Of the old revision (the base, or `HEAD` under working-tree
//! changes), its path is followed through a rename to the file's new name, a line the change
//! removed stays on the old side, and an unchanged line moves by what the hunks above it added
//! and removed. Whatever cannot be shown in the diff is listed as [`Unplaced`] with its
//! [`Reason`], never dropped.

use std::collections::HashMap;

use super::findings::Finding;
use super::gate::{Analysis, is_object_id};
use crate::git::changed_lines::{FileHunks, Hunk};

/// The revisions a diff compares, as full object ids; `None` for a side that is no commit
/// (the working tree or the index, or nothing before a root commit).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Revisions<'a> {
    pub old: Option<&'a str>,
    pub new: Option<&'a str>,
}

/// Which lines of a changed file findings may be shown on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Only the lines the change added or removed.
    #[default]
    ChangedLines,
    /// Any line of a changed file (an unchanged one shown as context).
    ChangedFiles,
}

/// A side of the diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Side {
    Old,
    New,
}

/// Where in a changed file a finding is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The finding has no line: it is about the whole file.
    File,
    /// A line of the given side (`Old` only for a line the change removed); `changed` is false
    /// for an unchanged line, which only [`Scope::ChangedFiles`] places.
    Line {
        side: Side,
        line: u32,
        changed: bool,
    },
}

/// A finding (by its index in the findings given) shown in a changed file (by its index in the
/// diff given, whose `path` is the file's new name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub finding: usize,
    pub file: usize,
    pub spot: Spot,
}

/// Why a finding is not shown in the diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The analysis records no commit, or the diff has no commit to compare it with.
    RevisionUnknown,
    /// The analysis is of neither revision the diff compares.
    RevisionMismatch,
    /// The finding is about the project, not a file.
    ProjectLevel,
    /// The change does not touch its file.
    NotInDiff,
    /// The change deletes its file (an analysis of the old revision).
    FileDeleted,
    /// Its file is binary in the diff, so it has no lines to show.
    Binary,
    /// Its line is not one the change added or removed ([`Scope::ChangedLines`]).
    OutsideChanges,
}

/// A finding (by its index in the findings given) the diff cannot show, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Unplaced {
    pub finding: usize,
    pub reason: Reason,
}

/// Every finding, either placed or unplaced, each in the order given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placement {
    /// The side the analysis is of; `None` when it is of neither (all findings unplaced).
    pub side: Option<Side>,
    pub placed: Vec<Placed>,
    pub unplaced: Vec<Unplaced>,
}

impl Placement {
    /// The findings placed in the changed file `file` (its index in the diff).
    pub(crate) fn in_file(&self, file: usize) -> impl Iterator<Item = &Placed> {
        self.placed.iter().filter(move |p| p.file == file)
    }
}

/// Places `findings` of `analysis` (of the SonarQube project `project`) in `diff`, which
/// compares `revisions`; `diff` is read with renames detected (`git diff -M`, as
/// [`crate::git::changed_lines::read`] does).
pub(crate) fn place(
    findings: &[Finding],
    project: &str,
    analysis: &Analysis,
    diff: &[FileHunks],
    revisions: Revisions<'_>,
    scope: Scope,
) -> Placement {
    let mut out = Placement::default();
    let side = match side_of(analysis, revisions) {
        Ok(side) => side,
        Err(reason) => {
            out.unplaced = (0..findings.len())
                .map(|finding| Unplaced { finding, reason })
                .collect();
            return out;
        }
    };
    out.side = Some(side);
    let names = named(diff, side);
    for (index, finding) in findings.iter().enumerate() {
        match spot(finding, project, (diff, &names), side, scope) {
            Ok((file, spot)) => out.placed.push(Placed {
                finding: index,
                file,
                spot,
            }),
            Err(reason) => out.unplaced.push(Unplaced {
                finding: index,
                reason,
            }),
        }
    }
    out
}

/// Which revision of the diff the analysis is of. Only full object ids are compared.
fn side_of(analysis: &Analysis, revisions: Revisions<'_>) -> Result<Side, Reason> {
    let analyzed = analysis
        .revision
        .as_deref()
        .filter(|r| is_object_id(r))
        .ok_or(Reason::RevisionUnknown)?;
    let same = |rev: Option<&str>| {
        rev.filter(|r| is_object_id(r))
            .map(|r| r.eq_ignore_ascii_case(analyzed))
    };
    match (same(revisions.new), same(revisions.old)) {
        (Some(true), _) => Ok(Side::New),
        (_, Some(true)) => Ok(Side::Old),
        (None, None) => Err(Reason::RevisionUnknown),
        _ => Err(Reason::RevisionMismatch),
    }
}

fn spot(
    finding: &Finding,
    project: &str,
    (diff, names): (&[FileHunks], &HashMap<&str, usize>),
    side: Side,
    scope: Scope,
) -> Result<(usize, Spot), Reason> {
    let path = finding.path.as_deref().ok_or(Reason::ProjectLevel)?;
    let file = find(names, path, project).ok_or(Reason::NotInDiff)?;
    let entry = &diff[file];
    if entry.deleted {
        return Err(Reason::FileDeleted);
    }
    let Some(line) = finding.line else {
        return Ok((file, Spot::File));
    };
    if entry.binary {
        return Err(Reason::Binary);
    }
    let spot = match side {
        Side::New => new_side(&entry.hunks, line),
        Side::Old => old_side(&entry.hunks, line),
    };
    match spot {
        Spot::Line { changed: false, .. } if scope == Scope::ChangedLines => {
            Err(Reason::OutsideChanges)
        }
        spot => Ok((file, spot)),
    }
}

/// A new-side line: changed when a hunk added it.
fn new_side(hunks: &[Hunk], line: u32) -> Spot {
    let changed = hunks
        .iter()
        .filter_map(Hunk::new_lines)
        .any(|(a, b)| (a..=b).contains(&line));
    Spot::Line {
        side: Side::New,
        line,
        changed,
    }
}

/// An old-side line: kept there when a hunk removed it, else moved to where it is after the
/// change.
fn old_side(hunks: &[Hunk], line: u32) -> Spot {
    let removed = hunks
        .iter()
        .filter_map(Hunk::old_lines)
        .any(|(a, b)| (a..=b).contains(&line));
    if removed {
        return Spot::Line {
            side: Side::Old,
            line,
            changed: true,
        };
    }
    // A hunk is above the line when it removed lines before it, or inserted after an earlier
    // line (`-n,0` inserts after line n).
    let shift: i64 = hunks
        .iter()
        .filter(|h| h.old_start.saturating_add(h.old_count.max(1)) <= line)
        .map(|h| i64::from(h.new_count) - i64::from(h.old_count))
        .sum();
    let moved = (i64::from(line) + shift).clamp(1, i64::from(u32::MAX));
    Spot::Line {
        side: Side::New,
        line: u32::try_from(moved).unwrap_or(u32::MAX),
        changed: false,
    }
}

/// The changed files by the name they have on `side` (the first of a name). A copy's source is
/// not the copy, and a file a side does not have (added, or deleted) has no name there. Looked
/// up once per finding, so that a large change with many findings stays linear.
fn named(diff: &[FileHunks], side: Side) -> HashMap<&str, usize> {
    let mut names = HashMap::with_capacity(diff.len());
    for (index, file) in diff.iter().enumerate() {
        let name = match side {
            Side::New if !file.deleted => file.path.as_str(),
            Side::Old if !file.added && !file.copied => {
                file.old_path.as_deref().unwrap_or(&file.path)
            }
            _ => continue,
        };
        names.entry(name).or_insert(index);
    }
    names
}

/// The changed file `path` names: the exact name first, then the name normalized from a
/// SonarQube component key.
fn find(names: &HashMap<&str, usize>, path: &str, project: &str) -> Option<usize> {
    names.get(path).copied().or_else(|| {
        let normal = normalize(path, project);
        (normal != path)
            .then(|| names.get(normal.as_str()).copied())
            .flatten()
    })
}

/// A repository path from what SonarQube reported: a component key keeps its `project:`
/// prefix when the issue's component had no path, and a scan on Windows may report `\`.
pub(crate) fn normalize(path: &str, project: &str) -> String {
    let path = path
        .strip_prefix(project)
        .and_then(|rest| rest.strip_prefix(':'))
        .filter(|_| !project.is_empty())
        .unwrap_or(path);
    let mut path = path.replace('\\', "/");
    while let Some(rest) = path.strip_prefix("./").or_else(|| path.strip_prefix('/')) {
        path = rest.to_owned();
    }
    path
}

#[cfg(test)]
#[path = "positions_tests.rs"]
mod tests;
