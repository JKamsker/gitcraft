//! The findings overlay's own state and words: which answer it keeps, which line a finding
//! marks, what the line over the diff says, and where a finding opens.

use std::collections::HashMap;
use std::sync::Arc;

use super::super::findings_view::{banner_text, mark_text, row_text, why_text};
use super::*;
use crate::analysis::findings::{Quality, Severity};
use crate::repo::diff::DiffLine;
use crate::repo::file_view::{FileTab, FileViewAct};

const SHA: &str = "be6c75b85da526349c44e3978374c95e0b80a96d";

fn finding(path: Option<&str>, line: Option<u32>, severity: Severity) -> Finding {
    Finding {
        key: "AX-1".into(),
        rule: "rust:S1481".into(),
        message: "Remove this unused variable.".into(),
        path: path.map(str::to_owned),
        line,
        severity: Some(severity),
        qualities: [Some(Quality::Maintainability), None, None],
        status: Some("OPEN".into()),
        link: "https://sonar.example.com/project/issues?open=AX-1".into(),
    }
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

/// A gutter with a high finding on added line 2, a low one on removed line 5 and on
/// unchanged line 7, and one about the whole file.
fn gutter() -> Gutter {
    Gutter {
        analyzed: SHA.into(),
        project: "my:project".into(),
        side: Side::New,
        findings: vec![
            finding(Some("src/a.rs"), Some(2), Severity::High),
            finding(Some("src/a.rs"), Some(5), Severity::Low),
            finding(Some("src/a.rs"), Some(7), Severity::Low),
            finding(Some("src/a.rs"), None, Severity::Medium),
        ],
        lines: HashMap::from([
            ((Side::New, 2), vec![0]),
            ((Side::Old, 5), vec![1]),
            ((Side::New, 7), vec![2]),
        ]),
        listed: vec![(3, Why::WholeFile)],
    }
}

fn data() -> DiffData {
    DiffData {
        lines: vec![
            line(Kind::Hunk, None, None),
            line(Kind::Del, Some(5), None),
            line(Kind::Add, None, Some(2)),
            line(Kind::Context, Some(9), Some(7)),
            // Old line 2 is not the new line 2.
            line(Kind::Del, Some(2), None),
        ],
        ..DiffData::default()
    }
}

fn shown(overlay: &mut Overlay) {
    let ticket = overlay.begin(1, 10, SHA);
    overlay.accept(ticket, Ok(Status::Shown(Arc::new(gutter()))));
}

#[test]
fn a_finding_marks_the_line_of_its_side_only() -> Result<(), String> {
    let mut overlay = Overlay::default();
    let data = data();
    assert!(
        overlay.notes(&data, 2).is_none(),
        "nothing before an answer"
    );
    shown(&mut overlay);
    let marked = |i| overlay.notes(&data, i).map(|(_, found)| found.to_vec());
    assert_eq!(marked(0), None, "a hunk header has no mark");
    assert_eq!(
        marked(1),
        Some(vec![1]),
        "a removed line, by its old number"
    );
    assert_eq!(marked(2), Some(vec![0]), "an added line, by its new number");
    assert_eq!(
        marked(3),
        Some(vec![2]),
        "an unchanged line, by its new number"
    );
    assert_eq!(marked(4), None, "the old line 2 is not the new line 2");
    let (g, found) = overlay.notes(&data, 2).ok_or("marked")?;
    let high = Severity::label(Some(Severity::High));
    assert!(
        mark_text(g, found).contains(high),
        "{}",
        mark_text(g, found)
    );
    Ok(())
}

#[test]
fn a_later_placement_replaces_an_earlier_one_and_off_forgets_everything() {
    let mut overlay = Overlay::default();
    let first = overlay.begin(1, 10, SHA);
    let second = overlay.begin(2, 10, SHA);
    overlay.accept(first, Ok(Status::Unavailable));
    assert!(overlay.status().is_none(), "an answer replaced is dropped");
    overlay.accept(second, Ok(Status::Shown(Arc::new(gutter()))));
    assert!(matches!(overlay.status(), Some(Ok(Status::Shown(_)))));
    assert!(overlay.asked_for(2, SHA));
    assert!(!overlay.asked_for(2, "other"), "a moved HEAD asks again");

    // The gate answered again: asked again, the marks kept (pending) while the lines and HEAD
    // are the same.
    overlay.forget();
    assert!(!overlay.asked_for(2, SHA));
    overlay.begin(2, 10, SHA);
    assert!(overlay.pending());
    assert!(overlay.notes(&data(), 2).is_some());
    // Another HEAD: nothing is kept, so no marks of a commit no longer checked out.
    overlay.begin(2, 10, "bfe36592eb7f9f2708b5d358b5b5f33ed535c8cf");
    assert!(overlay.status().is_none());
    assert!(!overlay.pending());

    // Settled at once: stale, no marks.
    overlay.settle(3, 10, SHA, Status::Stale(Stale::Gate));
    assert!(overlay.notes(&data(), 2).is_none());
    assert_eq!(overlay.status(), Some(&Ok(Status::Stale(Stale::Gate))));

    shown(&mut overlay);
    overlay.sync(true);
    assert!(overlay.status().is_some(), "on: kept");
    overlay.sync(false);
    assert!(overlay.status().is_none(), "off: forgotten");
    assert!(!overlay.asked_for(1, SHA));
}

#[test]
fn the_banner_says_whose_findings_or_why_none_is_shown() {
    let text =
        |status: Result<Status, String>, pending| banner_text(&status, pending).unwrap_or_default();
    let (current, _, warn) = text(Ok(Status::Shown(Arc::new(gutter()))), false);
    assert!(!warn);
    assert!(current.contains("be6c75b8"), "{current}");
    assert!(current.contains('3'), "three marked: {current}");
    let (again, _, warn) = text(Ok(Status::Shown(Arc::new(gutter()))), true);
    assert!(!warn);
    assert_eq!(again, crate::i18n::text("diff-findings-checking-again"));
    let mut empty = gutter();
    empty.findings.clear();
    empty.lines.clear();
    empty.listed.clear();
    let (none, _, _) = text(Ok(Status::Shown(Arc::new(empty))), false);
    assert!(none.contains("be6c75b8"), "{none}");

    // Every stale case warns and names why.
    for (stale, id) in [
        (Stale::Gate, "diff-findings-stale-gate"),
        (Stale::Changed, "diff-findings-stale-changed"),
        (Stale::NoCommit, "diff-findings-stale-commit"),
    ] {
        let (said, tip, warn) = text(Ok(Status::Stale(stale)), false);
        assert!(warn);
        assert_eq!(said, crate::i18n::text(id));
        assert_eq!(tip, crate::i18n::text("diff-findings-stale-tip"));
    }
    let (other, _, warn) = text(Ok(Status::Stale(Stale::OtherCommit(SHA.into()))), false);
    assert!(warn && other.contains("be6c75b8"), "{other}");
    let (failed, tip, warn) = text(Ok(Status::Failed("refused".into())), false);
    assert!(warn && failed.contains("refused") && tip == "refused");
    assert!(text(Err("git failed".into()), false).2);
    assert!(!text(Ok(Status::Unavailable), false).2);
    assert!(!text(Ok(Status::Checking), false).2);
}

#[test]
fn every_reason_reads_as_words() {
    let reasons = [
        Why::WholeFile,
        Why::Hidden,
        Why::Unplaced(Reason::ProjectLevel),
        Why::Unplaced(Reason::NotInDiff),
        Why::Unplaced(Reason::FileDeleted),
        Why::Unplaced(Reason::Binary),
        Why::Unplaced(Reason::OutsideChanges),
        Why::Unplaced(Reason::RevisionMismatch),
    ];
    let words: std::collections::HashSet<&str> = reasons.iter().map(|&w| why_text(w)).collect();
    assert_eq!(words.len(), reasons.len(), "each reason has its own words");
    let g = gutter();
    let row = row_text(&g, &g.findings[3], Why::WholeFile);
    assert!(
        row.contains("src/a.rs") && row.contains(why_text(Why::WholeFile)),
        "{row}"
    );
}

#[test]
fn a_finding_opens_its_file_at_its_line_at_the_analyzed_commit() {
    let at = |f: &Finding| match open_at(f, "my:project", SHA) {
        Some(Action::FileView(FileViewAct::BlameAt { path, rev, line })) => {
            Some((path, rev, Some(line), None))
        }
        Some(Action::FileView(FileViewAct::Open { path, rev, tab })) => {
            Some((path, rev, None, Some(tab)))
        }
        _ => None,
    };
    assert_eq!(
        at(&finding(Some("src/a.rs"), Some(12), Severity::High)),
        Some(("src/a.rs".into(), Some(SHA.into()), Some(12), None))
    );
    // A path SonarQube reported with the project key and Windows separators.
    assert_eq!(
        at(&finding(
            Some("my:project:src\\b.rs"),
            Some(1),
            Severity::Low
        )),
        Some(("src/b.rs".into(), Some(SHA.into()), Some(1), None))
    );
    // About the whole file: the file, whole.
    assert_eq!(
        at(&finding(Some("src/a.rs"), None, Severity::Low)),
        Some((
            "src/a.rs".into(),
            Some(SHA.into()),
            None,
            Some(FileTab::File)
        ))
    );
    // About the project: nothing to open here.
    assert_eq!(at(&finding(None, None, Severity::Low)), None);
}
