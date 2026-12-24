//! The most findings a report holds (1,000): kept on this computer and listed in the popup; and
//! twenty times as many placed in a change of 20,000 files, where work that grows with findings
//! times files would take several times the limit and work linear in both a fraction of it.
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;

use super::overlay::{Changed, gutter_of};
use super::popup_tests::{chip, popup};
use super::read::Answer;
use super::tab_tests::{HEAD, NEXT, connected, passed_answer};
use crate::analysis::cache::{Saved, Store, test_folder};
use crate::analysis::findings::{Finding, Quality, Report, Severity};
use crate::analysis::positions::{Revisions, Scope, place};
use crate::git::changed_lines::{FileHunks, Hunk};

const FINDINGS: usize = 1_000;
const LIMIT: Duration = Duration::from_secs(5);

fn finding(n: usize, path: String, line: usize) -> Finding {
    Finding {
        key: format!("AY{n:020}"),
        rule: "typescript:S3776".into(),
        message: format!("Finding number {n}"),
        path: Some(path),
        line: u32::try_from(line).ok(),
        severity: Severity::ALL.get(n % 5).copied(),
        qualities: [Some(Quality::Maintainability), None, None],
        status: Some("OPEN".into()),
        link: format!("https://sonar.example.com/project/issues?id=my%3Aproject&open=AY{n:020}"),
    }
}

fn report(findings: Vec<Finding>) -> Arc<Report> {
    Arc::new(Report {
        total: findings.len(),
        findings,
        consistent: true,
        read: crate::git::now(),
        ..Report::default()
    })
}

fn file(path: String, hunks: usize) -> FileHunks {
    FileHunks {
        path,
        hunks: (0..hunks)
            .filter_map(|n| u32::try_from(n * 10 + 1).ok())
            .map(|start| Hunk {
                old_start: start,
                old_count: 5,
                new_start: start,
                new_count: 5,
            })
            .collect(),
        ..FileHunks::default()
    }
}

#[test]
fn placing_findings_does_not_grow_with_findings_times_files() {
    const MANY: usize = 20_000;
    let path = |n: usize| format!("packages/component-{n}/src/index.ts");
    let mut diff: Vec<FileHunks> = (0..MANY).map(|n| file(path(n), 2)).collect();
    // One file with many hunks holds every tenth finding.
    diff.push(file("src/huge.ts".into(), 200));
    let findings: Vec<Finding> = (0..MANY)
        .map(|n| {
            if n % 10 == 0 {
                finding(n, "src/huge.ts".into(), n * 10 + 1)
            } else {
                // Named with the project's prefix, so the exact name is missed first.
                finding(n, format!("my:project:{}", path(MANY - 1 - n)), 1)
            }
        })
        .collect();
    let analysis = passed_answer(&connected())
        .result
        .ok()
        .and_then(|o| o.analysis)
        .unwrap_or_default();
    let started = Instant::now();
    let sides = [
        Revisions {
            old: Some(NEXT),
            new: Some(HEAD),
        },
        Revisions {
            old: Some(HEAD),
            new: Some(NEXT),
        },
    ];
    for revisions in sides {
        let placement = place(
            &findings,
            "my:project",
            &analysis,
            &diff,
            revisions,
            Scope::ChangedFiles,
        );
        assert_eq!(placement.placed.len(), MANY);
        let gutter = gutter_of(
            (&findings, "my:project", HEAD),
            &placement,
            &diff,
            "src/huge.ts",
            &Changed::default(),
        );
        assert_eq!(gutter.map(|g| g.findings.len()), Some(MANY / 10));
    }
    let took = started.elapsed();
    assert!(took < LIMIT, "{took:?}");
}

#[test]
fn a_full_report_of_the_longest_messages_is_kept_and_read_back() {
    let folder = std::env::temp_dir().join(format!(
        "gitcraft-quality-gate-performance-{}",
        std::process::id()
    ));
    let guard = test_folder::set(&folder);
    let findings = (0..FINDINGS)
        .map(|n| Finding {
            message: "\u{1F980}".repeat(500),
            ..finding(n, format!("{}/{n}.ts", "deep/".repeat(40)), n)
        })
        .collect();
    let answer = passed_answer(&connected());
    let started = Instant::now();
    let loaded = answer.result.ok().and_then(|observation| {
        let saved = Saved::new(
            answer.connection.clone(),
            answer.query.clone(),
            observation,
            crate::git::now(),
            Some(report(findings)),
        );
        Store::user().save(&saved);
        let loaded = Store::user().load(&answer.connection, &answer.query)?;
        (loaded == saved).then_some(loaded)
    });
    let took = started.elapsed();
    drop(guard);
    let _ = std::fs::remove_dir_all(&folder);
    let kept = loaded.and_then(|s| s.report.as_ref().map(|r| r.findings.len()));
    assert_eq!(kept, Some(FINDINGS), "within the size bound");
    assert!(took < LIMIT, "{took:?}");
}

#[test]
fn the_popup_lays_out_only_the_findings_in_view() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(2);
        let findings = (0..FINDINGS)
            .map(|n| finding(n, format!("src/f{n}.ts"), n + 1))
            .collect();
        let gate = &mut h.state_mut().tab.quality_gate;
        let number = gate.requests;
        gate.arrived(
            number,
            Answer {
                report: Some(Ok(report(findings))),
                ..passed_answer(&connection)
            },
        );
        h.run_steps(2);
        h.get_by_label(&chip("analysis-gate-passed")).click();
        h.run_steps(3);
        let rows = h.query_all_by_label_contains("Finding number").count();
        assert!((1..60).contains(&rows), "{rows} rows laid out");
        let count = crate::i18n::message(
            "analysis-findings-count",
            &[("shown", FINDINGS.into()), ("total", FINDINGS.into())],
        );
        assert!(h.query_by_label(&count).is_some(), "{count}");
        // The report is shared, not copied, by the answer, what is kept and each frame.
        let gate = &h.state().tab.quality_gate;
        let shared = gate.answer.as_ref().and_then(|a| match &a.report {
            Some(Ok(report)) => Some(Arc::strong_count(report)),
            _ => None,
        });
        assert_eq!(
            shared,
            Some(3),
            "the answer, the kept answer and what is known"
        );
        let started = Instant::now();
        h.run_steps(20);
        let took = started.elapsed();
        assert!(took < LIMIT, "{took:?}");
    });
}
