//! Placing findings in a diff: revision identity, both sides and line shifts; files and paths
//! in the submodules.
use super::*;

const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEW: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const DIFF: Revisions<'static> = Revisions {
    old: Some(OLD),
    new: Some(NEW),
};

fn finding(path: Option<&str>, line: Option<u32>) -> Finding {
    Finding {
        key: format!("{path:?}:{line:?}"),
        rule: "rust:S1".into(),
        message: "m".into(),
        path: path.map(str::to_owned),
        line,
        severity: None,
        qualities: [None; 3],
        status: None,
        link: String::new(),
    }
}

fn at(path: &str, line: u32) -> Finding {
    finding(Some(path), Some(line))
}

fn of(revision: &str) -> Analysis {
    Analysis {
        revision: Some(revision.to_owned()),
        ..Analysis::default()
    }
}

fn hunk(old_start: u32, old_count: u32, new_start: u32, new_count: u32) -> Hunk {
    Hunk {
        old_start,
        old_count,
        new_start,
        new_count,
    }
}

fn changed(path: &str, hunks: Vec<Hunk>) -> FileHunks {
    FileHunks {
        path: path.into(),
        hunks,
        ..FileHunks::default()
    }
}

fn line(side: Side, line: u32, changed: bool) -> Spot {
    Spot::Line {
        side,
        line,
        changed,
    }
}

/// Each finding's spot (`Ok((file, spot))`) or reason, in the order given.
/// Every finding must be exactly one of the two, each list in the order given.
fn outcome(placement: &Placement, count: usize) -> Vec<Result<(usize, Spot), Reason>> {
    let mut all: Vec<(usize, Result<(usize, Spot), Reason>)> = placement
        .placed
        .iter()
        .map(|p| (p.finding, Ok((p.file, p.spot))))
        .chain(
            placement
                .unplaced
                .iter()
                .map(|u| (u.finding, Err(u.reason))),
        )
        .collect();
    assert!(placement.placed.is_sorted_by_key(|p| p.finding));
    assert!(placement.unplaced.is_sorted_by_key(|u| u.finding));
    all.sort_by_key(|(finding, _)| *finding);
    let order: Vec<usize> = all.iter().map(|(finding, _)| *finding).collect();
    assert_eq!(order, (0..count).collect::<Vec<_>>());
    all.into_iter().map(|(_, outcome)| outcome).collect()
}

fn run(
    findings: &[Finding],
    revision: &str,
    diff: &[FileHunks],
    scope: Scope,
) -> Vec<Result<(usize, Spot), Reason>> {
    outcome(
        &place(findings, "proj", &of(revision), diff, DIFF, scope),
        findings.len(),
    )
}

#[test]
fn findings_of_neither_revision_are_all_unplaced() {
    let diff = [changed("a.rs", vec![hunk(1, 1, 1, 1)])];
    let findings = [at("a.rs", 1), finding(None, None)];
    let cases: [(Analysis, Revisions<'_>, Reason); 5] = [
        (Analysis::default(), DIFF, Reason::RevisionUnknown),
        (of("bbbbbbb"), DIFF, Reason::RevisionUnknown),
        (of(&"c".repeat(40)), DIFF, Reason::RevisionMismatch),
        (of(NEW), Revisions::default(), Reason::RevisionUnknown),
        (
            of(NEW),
            Revisions {
                old: Some(OLD),
                new: None,
            },
            Reason::RevisionMismatch,
        ),
    ];
    for (analysis, revisions, reason) in cases {
        let placement = place(
            &findings,
            "p",
            &analysis,
            &diff,
            revisions,
            Scope::default(),
        );
        assert_eq!(placement.side, None);
        assert!(placement.placed.is_empty());
        let want: Vec<_> = (0..2).map(|finding| Unplaced { finding, reason }).collect();
        assert_eq!(placement.unplaced, want, "{analysis:?} {revisions:?}");
    }
}

#[test]
fn the_analyzed_revision_picks_the_side_in_any_letter_case() {
    let diff = [changed("a.rs", vec![hunk(1, 1, 1, 1)])];
    let findings = [at("a.rs", 1)];
    let side = |analysis: Analysis, revisions| {
        place(
            &findings,
            "p",
            &analysis,
            &diff,
            revisions,
            Scope::default(),
        )
        .side
    };
    assert_eq!(side(of(&NEW.to_uppercase()), DIFF), Some(Side::New));
    assert_eq!(side(of(OLD), DIFF), Some(Side::Old));
    // Working-tree changes against `HEAD`, analyzed at `HEAD`.
    let worktree = Revisions {
        old: Some(OLD),
        new: None,
    };
    assert_eq!(side(of(OLD), worktree), Some(Side::Old));
    // A diff of a commit against itself shows the new side.
    let same = Revisions {
        old: Some(NEW),
        new: Some(NEW),
    };
    assert_eq!(side(of(NEW), same), Some(Side::New));
}

#[test]
fn new_side_findings_are_placed_on_changed_lines_and_files() {
    let diff = [
        changed("a.rs", vec![hunk(3, 1, 3, 2), hunk(9, 2, 10, 0)]),
        FileHunks {
            added: true,
            ..changed("new.rs", vec![hunk(0, 0, 1, 4)])
        },
    ];
    let findings = [
        at("a.rs", 4),
        at("a.rs", 7),
        finding(Some("a.rs"), None),
        finding(None, None),
        at("other.rs", 1),
        at("new.rs", 1),
        at("a.rs", 10),
    ];
    let changed_only = run(&findings, NEW, &diff, Scope::ChangedLines);
    assert_eq!(
        changed_only,
        [
            Ok((0, line(Side::New, 4, true))),
            Err(Reason::OutsideChanges),
            Ok((0, Spot::File)),
            Err(Reason::ProjectLevel),
            Err(Reason::NotInDiff),
            Ok((1, line(Side::New, 1, true))),
            // Line 10 is where lines were removed; it is an unchanged new-side line.
            Err(Reason::OutsideChanges),
        ]
    );
    let whole = run(&findings, NEW, &diff, Scope::ChangedFiles);
    assert_eq!(whole[1], Ok((0, line(Side::New, 7, false))));
    assert_eq!(whole[6], Ok((0, line(Side::New, 10, false))));
    assert_eq!(whole[4], Err(Reason::NotInDiff));
}

#[test]
fn old_side_lines_move_across_hunks_or_stay_where_they_were_removed() {
    // Replace line 3 by two lines, insert two after line 5, remove lines 10-12.
    let diff = [changed(
        "a.rs",
        vec![hunk(3, 1, 3, 2), hunk(5, 0, 7, 2), hunk(10, 3, 13, 0)],
    )];
    let lines = [1, 3, 4, 5, 6, 9, 10, 12, 13, 20];
    let findings: Vec<_> = lines.iter().map(|l| at("a.rs", *l)).collect();
    let got = run(&findings, OLD, &diff, Scope::ChangedFiles);
    let want = [
        line(Side::New, 1, false),
        line(Side::Old, 3, true),
        line(Side::New, 5, false),
        line(Side::New, 6, false),
        line(Side::New, 9, false),
        line(Side::New, 12, false),
        line(Side::Old, 10, true),
        line(Side::Old, 12, true),
        line(Side::New, 13, false),
        line(Side::New, 20, false),
    ];
    assert_eq!(got, want.map(|s| Ok((0, s))));
    // Only the removed lines are changes.
    let changed_only = run(&findings, OLD, &diff, Scope::ChangedLines);
    let placed: Vec<_> = changed_only.iter().filter_map(|r| r.ok()).collect();
    assert_eq!(
        placed,
        [
            (0, line(Side::Old, 3, true)),
            (0, line(Side::Old, 10, true)),
            (0, line(Side::Old, 12, true)),
        ]
    );
}

#[path = "positions_files_tests.rs"]
mod files;

#[path = "positions_paths_tests.rs"]
mod paths;
