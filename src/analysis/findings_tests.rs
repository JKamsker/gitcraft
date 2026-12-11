//! Normalization of both severity schemes, filters, and when a report counts as verified.
use super::super::gate::{ServerGate, Stale, Unavailable, Verdict};
use super::*;

fn finding(key: &str, class: Class, path: Option<&str>, line: Option<u32>) -> Finding {
    Finding {
        key: key.into(),
        rule: "rust:S1".into(),
        message: "m".into(),
        path: path.map(str::to_owned),
        line,
        severity: class.severity,
        qualities: class.qualities,
        status: None,
        link: String::new(),
    }
}

#[test]
fn legacy_severities_and_types_map_onto_the_impact_scale() {
    let cases = [
        ("BLOCKER", "BUG", Severity::Blocker, Quality::Reliability),
        (
            "CRITICAL",
            "VULNERABILITY",
            Severity::High,
            Quality::Security,
        ),
        (
            "MAJOR",
            "CODE_SMELL",
            Severity::Medium,
            Quality::Maintainability,
        ),
        (
            "MINOR",
            "SECURITY_HOTSPOT",
            Severity::Low,
            Quality::Security,
        ),
        (
            "INFO",
            "CODE_SMELL",
            Severity::Info,
            Quality::Maintainability,
        ),
    ];
    for (severity, kind, want, quality) in cases {
        let class = Class::of(&[], Some(severity), Some(kind));
        assert_eq!(class.severity, Some(want), "{severity}");
        assert_eq!(class.qualities().collect::<Vec<_>>(), [quality]);
    }
    let unknown = Class::of(&[], Some("SEVERE"), Some("NOTE"));
    assert_eq!(unknown.severity, None);
    assert_eq!(unknown.qualities().count(), 0);
}

#[test]
fn impacts_win_over_the_legacy_fields_and_the_worst_impact_leads() {
    // A 10.x answer carries both; the legacy pair says MINOR code smell.
    let class = Class::of(
        &[
            ("MAINTAINABILITY", "LOW"),
            ("RELIABILITY", "HIGH"),
            ("MAINTAINABILITY", "MEDIUM"),
        ],
        Some("MINOR"),
        Some("CODE_SMELL"),
    );
    assert_eq!(class.severity, Some(Severity::High));
    assert_eq!(
        class.qualities().collect::<Vec<_>>(),
        [Quality::Reliability, Quality::Maintainability]
    );
    // 10.8+ adds BLOCKER and INFO to the impact scale.
    let blocker = Class::of(&[("SECURITY", "BLOCKER")], None, None);
    assert_eq!(blocker.severity, Some(Severity::Blocker));
    let info = Class::of(&[("SECURITY", "INFO")], None, None);
    assert_eq!(info.severity, Some(Severity::Info));
    // Unrecognized impacts fall back to the legacy fields.
    let fallback = Class::of(&[("USABILITY", "EXTREME")], Some("MAJOR"), Some("BUG"));
    assert_eq!(fallback.severity, Some(Severity::Medium));
    assert_eq!(
        fallback.qualities().collect::<Vec<_>>(),
        [Quality::Reliability]
    );
}

#[test]
fn filters_keep_a_minimum_severity_and_any_affected_quality() {
    let high_bug = finding(
        "a",
        Class::of(&[("RELIABILITY", "HIGH"), ("SECURITY", "LOW")], None, None),
        None,
        None,
    );
    let minor_smell = finding(
        "b",
        Class::of(&[], Some("MINOR"), Some("CODE_SMELL")),
        None,
        None,
    );
    let unknown = finding("c", Class::of(&[], None, None), None, None);
    let all = Filter::default();
    assert!(all.matches(&high_bug) && all.matches(&minor_smell) && all.matches(&unknown));
    let medium = Filter {
        severity: Some(Severity::Medium),
        ..Filter::default()
    };
    assert!(medium.matches(&high_bug));
    assert!(!medium.matches(&minor_smell));
    assert!(
        !medium.matches(&unknown),
        "an unknown severity meets no minimum"
    );
    let security = Filter {
        quality: Some(Quality::Security),
        ..Filter::default()
    };
    assert!(security.matches(&high_bug), "a secondary impact counts");
    assert!(!security.matches(&minor_smell));
}

#[test]
fn reports_sort_by_severity_then_place_and_missing_measures_stay_unknown() {
    let mut report = Report {
        measures: vec![(Metric::NewCoverage, 81.5)],
        findings: vec![
            finding(
                "1",
                Class::of(&[], Some("MINOR"), None),
                Some("a.rs"),
                Some(3),
            ),
            finding("2", Class::of(&[], None, None), Some("a.rs"), Some(1)),
            finding(
                "3",
                Class::of(&[], Some("BLOCKER"), None),
                Some("b.rs"),
                Some(9),
            ),
            finding(
                "4",
                Class::of(&[], Some("MINOR"), None),
                Some("a.rs"),
                Some(2),
            ),
        ],
        total: 4,
        consistent: true,
    };
    report.sort();
    let keys: Vec<&str> = report.findings.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["3", "4", "1", "2"]);
    assert_eq!(report.measure(Metric::NewCoverage), Some(81.5));
    assert_eq!(report.measure(Metric::NewReliability), None);
    assert!(Metric::NewCoverage.percent() && !Metric::NewLines.percent());
    assert!(Metric::NewLines.new_code() && !Metric::Coverage.new_code());
}

#[test]
fn only_a_verified_and_consistent_analysis_shows_findings() {
    let consistent = Report {
        consistent: true,
        ..Report::default()
    };
    let changed = Report::default();
    assert!(verified(&Verdict::Passed, &consistent));
    assert!(verified(&Verdict::Failed, &consistent));
    assert!(!verified(&Verdict::Failed, &changed));
    let unverified = [
        Verdict::Pending,
        Verdict::Unavailable(Unavailable::NotAnalyzed),
        Verdict::Stale(Stale::RevisionUnknown, ServerGate::Ok),
        Verdict::Stale(
            Stale::Mismatch {
                analyzed: "a".into(),
                open: "b".into(),
            },
            ServerGate::Error,
        ),
        Verdict::Stale(Stale::TaskFailed, ServerGate::Ok),
    ];
    for verdict in unverified {
        assert!(!verified(&verdict, &consistent), "{verdict:?}");
    }
}
