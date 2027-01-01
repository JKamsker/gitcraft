//! New-code reads that must not be trusted or must fail: refusals and rate limits, a wrong
//! branch or pull request, foreign findings, an analysis landing mid-read; and what one client
//! reads only once.
use super::super::{Failure, Provider, Target};
use super::Edition;
use super::new_code_fake::*;

#[test]
fn refusals_and_rate_limits_are_typed_failures() {
    let cases: [(Server, Failure); 4] = [
        (
            Server {
                measures: vec![Err(Failure::Forbidden)],
                ..Server::default()
            },
            Failure::Forbidden,
        ),
        (
            Server {
                issues: Box::new(|_| Err(Failure::Forbidden)),
                ..Server::default()
            },
            Failure::Forbidden,
        ),
        (
            Server {
                issues: Box::new(|_| Err(Failure::Http(404))),
                ..Server::default()
            },
            Failure::ProjectNotFound,
        ),
        (
            Server {
                issues: Box::new(|p| {
                    if p == 1 {
                        page(250, p)
                    } else {
                        Err(Failure::RateLimited(Some(30)))
                    }
                }),
                ..Server::default()
            },
            Failure::RateLimited(Some(30)),
        ),
    ];
    for (server, failure) in cases {
        let (mut c, _) = client(Edition::Server, server);
        assert_eq!(c.new_code(&branch("main"), &observed()), Err(failure));
    }
}

/// A real server answers 404 for a metric it does not know and for a project that is gone, and an
/// empty list for the findings of one that is gone.
#[test]
fn a_project_deleted_mid_read_is_not_found_rather_than_without_metrics() {
    for query in [branch("main"), query(Target::PullRequest("42".into()))] {
        let (mut c, _) = client(
            Edition::Server,
            Server {
                measures: Vec::new(),
                newest_key: "",
                ..Server::default()
            },
        );
        assert_eq!(
            c.new_code(&query, &observed()),
            Err(Failure::ProjectNotFound),
            "{query:?}"
        );
    }
}

#[test]
fn a_wrong_branch_or_pull_request_reads_nothing_and_foreign_findings_spoil_the_report()
-> Result<(), String> {
    let (mut c, calls) = client(Edition::Server, Server::default());
    assert_eq!(c.new_code(&branch("gone"), &observed()), Ok(None));
    let pr = query(Target::PullRequest("7".into()));
    assert_eq!(c.new_code(&pr, &observed()), Ok(None));
    assert!(issue_calls(&calls).is_empty(), "nothing else is asked for");
    // A finding labelled with another branch or pull request.
    for label in [r#""branch":"other""#, r#""pullRequest":"9""#] {
        let body = format!(
            r#"{{"paging":{{"total":1}},"issues":[{{"key":"x","component":"c",{label}}}]}}"#
        );
        let (mut c, _) = client(
            Edition::Server,
            Server {
                issues: Box::new(move |_| Ok(body.clone())),
                ..Server::default()
            },
        );
        let report = c
            .new_code(&branch("feature/x"), &observed())
            .map_err(|e| format!("{e:?}"))?
            .ok_or("analyzed")?;
        assert!(!report.consistent, "{label}");
        assert!(report.findings.is_empty());
    }
    Ok(())
}

#[test]
fn an_analysis_landing_mid_read_makes_the_report_inconsistent() -> Result<(), String> {
    let (mut c, _) = client(
        Edition::Server,
        Server {
            newest_key: "AX-2",
            ..Server::default()
        },
    );
    let report = c
        .new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert!(!report.consistent);
    let (mut c, _) = client(
        Edition::Server,
        Server {
            pr_sha: OLD,
            ..Server::default()
        },
    );
    let pr = query(Target::PullRequest("42".into()));
    let report = c
        .new_code(&pr, &observed())
        .map_err(|e| format!("{e:?}"))?
        .ok_or("analyzed")?;
    assert!(!report.consistent);
    Ok(())
}

#[test]
fn one_client_reads_the_version_branches_and_organization_once() -> Result<(), String> {
    let measures = || Ok(r#"{"component":{"measures":[]}}"#.into());
    let (mut c, calls) = client(
        Edition::Cloud,
        Server {
            measures: vec![measures(), measures()],
            ..Server::default()
        },
    );
    c.new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?;
    c.new_code(&branch("main"), &observed())
        .map_err(|e| format!("{e:?}"))?;
    let calls = calls.borrow();
    for once in [
        "api/server/version",
        "api/components/show",
        "api/project_branches/list",
    ] {
        assert_eq!(
            calls.iter().filter(|p| p.starts_with(once)).count(),
            1,
            "{once}"
        );
    }
    Ok(())
}
