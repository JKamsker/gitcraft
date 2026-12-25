//! What the findings overlay is given: the gate's stale rule decides whether there is
//! anything to place, and the placement of the file shown becomes its marks and its list.

use std::time::Instant;

use super::super::Answer;
use super::super::tab_tests::{HEAD, NEXT, connected, passed_answer, tab};
use super::*;
use crate::analysis::findings::{Quality, Report, Severity};
use crate::analysis::gate::Analysis;
use crate::analysis::positions::{Reason, Revisions, Scope, Side, place};
use crate::analysis::{Failure, Query, Target};
use crate::git::changed_lines::Hunk;
use crate::repo::diff::DiffLine;

const OLD: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";

fn finding(path: Option<&str>, line: Option<u32>, severity: Severity) -> Finding {
    Finding {
        key: format!("AX-{path:?}-{line:?}"),
        rule: "rust:S1481".into(),
        message: "Remove this unused variable.".into(),
        path: path.map(str::to_owned),
        line,
        severity: Some(severity),
        qualities: [Some(Quality::Reliability), None, None],
        status: None,
        link: "https://sonar.example.com/x".into(),
    }
}

fn analysis(revision: &str) -> Analysis {
    Analysis {
        key: Some("AX".into()),
        date: None,
        revision: Some(revision.into()),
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

/// `src/new.rs`, renamed from `src/old.rs`: line 3 replaced (old 3 → new 3, 4) and line 20
/// removed; `src/other.rs` changed too.
fn diff() -> Vec<FileHunks> {
    vec![
        FileHunks {
            path: "src/new.rs".into(),
            old_path: Some("src/old.rs".into()),
            hunks: vec![hunk(3, 1, 3, 2), hunk(20, 1, 20, 0)],
            ..FileHunks::default()
        },
        FileHunks {
            path: "src/other.rs".into(),
            hunks: vec![hunk(1, 1, 1, 1)],
            ..FileHunks::default()
        },
    ]
}

fn line(kind: Kind, old: Option<u32>, new: Option<u32>) -> DiffLine {
    DiffLine {
        kind,
        old,
        new,
        text: String::new(),
        raw: String::new(),
    }
}

/// The diff of `src/new.rs` as the view shows it: lines 2 to 5 around the change, the
/// removed line 20 with line 19 before it.
fn shown() -> Changed {
    let mut data = DiffData::default();
    data.lines = vec![
        line(Kind::Context, Some(2), Some(2)),
        line(Kind::Del, Some(3), None),
        line(Kind::Add, None, Some(3)),
        line(Kind::Add, None, Some(4)),
        line(Kind::Context, Some(4), Some(5)),
        line(Kind::Context, Some(19), Some(20)),
        line(Kind::Del, Some(20), None),
    ];
    Changed::of(&data)
}

fn gutter(findings: &[Finding], revision: &str) -> Option<Gutter> {
    let diff = diff();
    let revisions = Revisions {
        old: Some(OLD),
        new: Some(HEAD),
    };
    let placement = place(
        findings,
        "my:project",
        &analysis(revision),
        &diff,
        revisions,
        Scope::ChangedFiles,
    );
    let context = (findings, "my:project", revision);
    gutter_of(context, &placement, &diff, "src/new.rs", &shown())
}

#[test]
fn the_new_side_marks_the_lines_shown_and_lists_the_rest_of_the_file() -> Result<(), String> {
    let findings = [
        finding(Some("src/new.rs"), Some(4), Severity::High),
        finding(Some("src/new.rs"), Some(5), Severity::Medium),
        finding(Some("my:project:src/new.rs"), None, Severity::Medium),
        finding(Some("src/new.rs"), Some(40), Severity::Low),
        finding(Some("src/other.rs"), Some(1), Severity::Low),
        finding(None, None, Severity::Info),
        finding(Some("src/untouched.rs"), Some(1), Severity::Info),
    ];
    let g = gutter(&findings, HEAD).ok_or("of the new side")?;
    assert_eq!(g.side, Side::New);
    assert_eq!(g.analyzed, HEAD);
    // Only the findings about this file, in the report's order.
    let keys: Vec<&str> = g.findings.iter().map(|f| f.key.as_str()).collect();
    let expected: Vec<&str> = findings[..4].iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, expected);
    assert_eq!(
        g.lines.get(&(Side::New, 4)),
        Some(&vec![0]),
        "an added line"
    );
    assert_eq!(
        g.lines.get(&(Side::New, 5)),
        Some(&vec![1]),
        "a context line"
    );
    assert_eq!(g.marked(), 2);
    assert_eq!(
        g.listed,
        vec![
            (2, Why::WholeFile),
            (3, Why::Unplaced(Reason::OutsideChanges))
        ]
    );
    Ok(())
}

#[test]
fn the_old_side_marks_removed_lines_and_follows_the_rename() -> Result<(), String> {
    let findings = [
        // Removed by the change: stays on the old side.
        finding(Some("src/old.rs"), Some(20), Severity::Blocker),
        // Unchanged, shifted by one (the hunk above added a line): new line 20, shown.
        finding(Some("src/old.rs"), Some(19), Severity::Low),
        // Removed, but the diff doesn't show it as removed (whitespace hidden, say).
        finding(Some("src/old.rs"), Some(3), Severity::Low),
    ];
    let mut shown = shown();
    shown.removed.remove(&3);
    let diff = diff();
    let revisions = Revisions {
        old: Some(OLD),
        new: Some(HEAD),
    };
    let placement = place(
        &findings,
        "my:project",
        &analysis(OLD),
        &diff,
        revisions,
        Scope::ChangedFiles,
    );
    let g = gutter_of(
        (&findings, "my:project", OLD),
        &placement,
        &diff,
        "src/new.rs",
        &shown,
    )
    .ok_or("of the old side")?;
    assert_eq!(g.side, Side::Old);
    assert_eq!(g.lines.get(&(Side::Old, 20)), Some(&vec![0]));
    assert_eq!(g.lines.get(&(Side::New, 20)), Some(&vec![1]));
    assert_eq!(g.listed, vec![(2, Why::Hidden)]);
    Ok(())
}

#[test]
fn an_analysis_of_neither_commit_gives_no_gutter() {
    let findings = [finding(Some("src/new.rs"), Some(4), Severity::High)];
    assert_eq!(gutter(&findings, NEXT), None);
}

/// `tab`'s gate answer with a report of `findings` read for it.
fn with_report(tab: &mut RepoTab, connection: &crate::connections::Context, consistent: bool) {
    let report = Report {
        findings: vec![finding(Some("src/new.rs"), Some(4), Severity::High)],
        total: 1,
        consistent,
        ..Report::default()
    };
    tab.quality_gate.answer = Some(Answer {
        report: Some(Ok(report.into())),
        ..passed_answer(connection)
    });
}

#[test]
fn findings_are_given_only_for_an_analysis_verified_for_head() {
    let ctx = egui::Context::default();
    let connection = connected();
    connection.run(|| {
        let mut tab = tab(&ctx, &connection);
        assert_eq!(tab.findings_input(&ctx).err(), Some(Status::Checking));
        with_report(&mut tab, &connection, true);
        let given = tab.findings_input(&ctx);
        assert!(
            matches!(&given, Ok((findings, project, analysis))
                if findings.findings.len() == 1
                    && project == "my:project"
                    && analysis.revision.as_deref() == Some(HEAD)),
            "verified: {:?}",
            given.as_ref().err()
        );
        // HEAD moved: stale at once, before the gate is read again.
        tab.refs.head = NEXT.into();
        assert_eq!(
            tab.findings_input(&ctx).err(),
            Some(Status::Stale(Stale::Gate))
        );
        tab.refs.head = HEAD.into();
        // A newer analysis landed while the findings were read.
        with_report(&mut tab, &connection, false);
        assert_eq!(
            tab.findings_input(&ctx).err(),
            Some(Status::Stale(Stale::Changed))
        );
        tab.quality_gate.answer = Some(Answer {
            report: Some(Err(Failure::Forbidden)),
            ..passed_answer(&connection)
        });
        assert_eq!(
            tab.findings_input(&ctx).err(),
            Some(Status::Failed(Failure::Forbidden.text()))
        );
        tab.quality_gate.answer = Some(Answer {
            result: Err(Failure::Unauthorized),
            ..passed_answer(&connection)
        });
        assert_eq!(
            tab.findings_input(&ctx).err(),
            Some(Status::Failed(Failure::Unauthorized.text()))
        );
        // Another branch's answer is not this checkout's.
        tab.quality_gate.answer = Some(Answer {
            query: Query {
                project: "my:project".into(),
                target: Target::Branch("other".into()),
            },
            at: Instant::now(),
            ..passed_answer(&connection)
        });
        assert_eq!(tab.findings_input(&ctx).err(), Some(Status::Checking));
    });
    // No connection, no binding: nothing to show.
    crate::connections::Context::default().run(|| {
        let tab = RepoTab::new_deferred("/nonexistent/findings-overlay".into(), &ctx);
        assert_eq!(tab.findings_input(&ctx).err(), Some(Status::Unavailable));
    });
}
