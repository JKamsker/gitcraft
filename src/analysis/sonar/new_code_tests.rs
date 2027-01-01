//! New-code metrics and findings against a mocked transport: paging past one page, the
//! parameters of each server generation, missing metrics and both severity schemes.
use super::super::Target;
use super::super::findings::{Metric, Quality, Severity};
use super::super::{Failure, Provider};
use super::Edition;
use super::new_code_fake::*;
use super::new_code_issues::{LISTED, PAGE_SIZE};

#[test]
fn paging_reads_past_one_page_until_the_total_and_stops_at_the_cap() -> Result<(), String> {
    let (mut c, calls) = client(
        Edition::Server,
        Server {
            issues: Box::new(|p| page(250, p)),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("feature/x"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert_eq!((report.findings.len(), report.total), (250, 250));
    assert!(report.consistent);
    assert_eq!(issue_calls(&calls).len(), 3);
    // Sorted by place within one severity, linked to the server's issue page.
    let first = &report.findings[0];
    assert_eq!(first.path.as_deref(), Some("src/f0.rs"));
    assert_eq!(
        first.link,
        "https://sonar.example.com/project/issues?id=my%3Aproject&branch=feature%2Fx&open=I0000"
    );
    // A huge backlog: capped, with the server's total kept.
    let (mut c, calls) = client(
        Edition::Server,
        Server {
            issues: Box::new(|p| page(5_000, p)),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    // One page tells how many there are, then the worst are asked for.
    assert_eq!(issue_calls(&calls).len(), 1 + LISTED / PAGE_SIZE);
    assert_eq!((report.findings.len(), report.total), (LISTED, 5_000));
    // A short page ends the read even if the total claims more; repeats are dropped.
    let (mut c, calls) = client(
        Edition::Server,
        Server {
            issues: Box::new(|_| {
                Ok(format!(
                    r#"{{"total":900,"issues":[{},{}],"components":[]}}"#,
                    issue(1),
                    issue(1)
                ))
            }),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert_eq!(issue_calls(&calls).len(), 1);
    assert_eq!(report.findings.len(), 1);
    Ok(())
}

#[test]
fn a_backlog_beyond_the_cap_lists_the_worst_wherever_they_are() -> Result<(), String> {
    // The parameter that selects what is shown as the severity, the worst one it takes, and how
    // many severities are asked for until the worst finding is found.
    for (edition, version, filter, until) in [
        (Edition::Server, "26.12", "impactSeverities=BLOCKER", 2),
        (Edition::Server, "10.7", "impactSeverities=HIGH", 1),
        (Edition::Server, "10.1", "severities=BLOCKER", 2),
        (Edition::Cloud, "8.0", "impactSeverities=BLOCKER", 2),
    ] {
        let (mut c, calls) = client(
            edition,
            Server {
                version,
                issues: Box::new(|p| page(1_203, p)),
                of_severity: Some(|severity, p| {
                    match severity {
                    "HIGH" | "CRITICAL" => Ok(r#"{"total":1,"issues":[
                        {"key":"worst","component":"my:project:src/z.rs","line":7,"severity":"CRITICAL"}]}"#
                        .into()),
                    "MEDIUM" | "MAJOR" => page(1_202, p),
                    _ => page(0, 1),
                }
                }),
                ..Server::default()
            },
        );
        let report = c
            .new_code(&branch("main"), &observed())
            .map_err(|e| format!("{e:?}"))?
            .ok_or("analyzed")?;
        assert_eq!((report.findings.len(), report.total), (LISTED, 1_203));
        assert_eq!(report.findings[0].key, "worst", "{version}");
        assert_eq!(report.findings[0].severity, Some(Severity::High));
        let asked = issue_calls(&calls);
        assert_eq!(asked.len(), 1 + until + LISTED / PAGE_SIZE, "{asked:#?}");
        assert!(asked[1].contains(&format!("&{filter}&p=1")), "{asked:#?}");
    }
    Ok(())
}

#[test]
fn a_backlog_is_listed_by_file_when_a_server_hides_that_it_is_too_old() -> Result<(), String> {
    let (mut c, _) = client(
        Edition::Server,
        Server {
            version: "",
            issues: Box::new(|p| page(1_203, p)),
            of_severity: Some(|_, _| Err(Failure::Http(400))),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert_eq!((report.findings.len(), report.total), (LISTED, 1_203));
    Ok(())
}

#[test]
fn parameters_follow_the_server_generation() -> Result<(), String> {
    let cases = [
        (
            Edition::Server,
            "10.6",
            "feature/x",
            "components=my%3Aproject&branch=feature%2Fx&inNewCodePeriod=true&resolved=false",
        ),
        (
            Edition::Server,
            "9.9.4",
            "main",
            "componentKeys=my%3Aproject&inNewCodePeriod=true&resolved=false",
        ),
        (
            Edition::Server,
            "8.9",
            "main",
            "componentKeys=my%3Aproject&sinceLeakPeriod=true&resolved=false",
        ),
        (
            Edition::Cloud,
            "8.0.0.1",
            "main",
            "componentKeys=my%3Aproject&sinceLeakPeriod=true&resolved=false",
        ),
    ];
    for (edition, version, name, expected) in cases {
        let (mut c, calls) = client(
            edition,
            Server {
                version,
                ..Server::default()
            },
        );
        c.new_code(&branch(name), &observed())
            .map_err(|e| format!("{e:?}"))?;
        let asked = issue_calls(&calls);
        assert!(asked[0].contains(expected), "{version}: {}", asked[0]);
    }
    // A pull request's issues are all new code: no new-code parameter.
    let (mut c, calls) = client(Edition::Server, Server::default());
    let pr = query(Target::PullRequest("42".into()));
    c.new_code(&pr, &observed()).map_err(|e| format!("{e:?}"))?;
    let asked = issue_calls(&calls);
    assert!(
        asked[0].contains("&pullRequest=42&resolved=false"),
        "{}",
        asked[0]
    );
    Ok(())
}

#[test]
fn missing_metrics_stay_unknown_and_older_metric_sets_are_asked_after_a_404() -> Result<(), String>
{
    let measures = r#"{"component":{"key":"my:project","measures":[
        {"metric":"new_bugs","period":{"index":1,"value":"2"}},
        {"metric":"new_software_quality_reliability_issues","period":{"index":1,"value":"3"}},
        {"metric":"new_code_smells","periods":[{"index":1,"value":"7"}]},
        {"metric":"coverage","value":"81.5"},
        {"metric":"new_reliability_issues","period":{"value":"{\"LOW\":1}"}},
        {"metric":"new_coverage"}]}}"#;
    let (mut c, calls) = client(
        Edition::Server,
        Server {
            version: "9.9",
            measures: vec![Err(Failure::Http(404)), Ok(measures.into())],
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert_eq!(
        calls
            .borrow()
            .iter()
            .filter(|p| p.starts_with("api/measures"))
            .count(),
        2
    );
    // Software-quality counts win over the legacy ones; a JSON-valued metric is skipped.
    assert_eq!(report.measure(Metric::NewReliability), Some(3.0));
    assert_eq!(report.measure(Metric::NewMaintainability), Some(7.0));
    assert_eq!(report.measure(Metric::Coverage), Some(81.5));
    assert_eq!(
        report.measure(Metric::NewCoverage),
        None,
        "no value is not zero"
    );
    assert_eq!(report.measure(Metric::NewSecurity), None);
    // No known metric set at all: no metrics, the findings are still read.
    let (mut c, calls) = client(
        Edition::Server,
        Server {
            measures: Vec::new(),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert!(report.measures.is_empty());
    assert_eq!(issue_calls(&calls).len(), 1);
    Ok(())
}

#[test]
fn both_severity_schemes_are_normalized_from_the_answer() -> Result<(), String> {
    let body = r#"{"paging":{"total":2},"issues":[
        {"key":"old","rule":"java:S1","component":"c1","severity":"CRITICAL","type":"VULNERABILITY","textRange":{"startLine":12}},
        {"key":"new","rule":"java:S2","component":"c2","severity":"MINOR","type":"CODE_SMELL","issueStatus":"CONFIRMED","status":"OPEN",
         "impacts":[{"softwareQuality":"MAINTAINABILITY","severity":"LOW"},{"softwareQuality":"RELIABILITY","severity":"BLOCKER"}]}],
        "components":[{"key":"c1","path":"src/A.java"},{"key":"c2","path":"src/B.java"}]}"#;
    let (mut c, _) = client(
        Edition::Server,
        Server {
            issues: Box::new(move |_| Ok(body.into())),
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    let [first, second] = report.findings.as_slice() else {
        return Err("two findings".into());
    };
    assert_eq!(first.key, "new", "the blocker sorts first");
    assert_eq!(first.severity, Some(Severity::Blocker));
    assert_eq!(
        first.qualities().collect::<Vec<_>>(),
        [Quality::Reliability, Quality::Maintainability]
    );
    assert_eq!(first.status.as_deref(), Some("CONFIRMED"));
    assert_eq!(second.severity, Some(Severity::High));
    assert_eq!(second.qualities().collect::<Vec<_>>(), [Quality::Security]);
    assert_eq!(
        (second.path.as_deref(), second.line),
        (Some("src/A.java"), Some(12))
    );
    Ok(())
}
