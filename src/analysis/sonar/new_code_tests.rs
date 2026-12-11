//! New-code metrics and findings against a mocked transport: paging, missing metrics, both
//! severity schemes, refusals, wrong branch or pull request, and an analysis landing mid-read.
use std::cell::RefCell;
use std::rc::Rc;

use super::super::findings::{Metric, Quality, Severity};
use super::super::gate::Analysis;
use super::super::{Failure, Provider, Query, Target};
use super::client::{Auth, Client};
use super::new_code::{MAX_PAGES, PAGE_SIZE};
use super::{Account, Edition};

const HEAD: &str = "be6c75b85da526349c44e3978374c95e0b80a96d";
const OLD: &str = "bfe36592eb7f9f2708b5d358b5b5f33ed535c8cf";

type Calls = Rc<RefCell<Vec<String>>>;
type Answer = Result<String, Failure>;

/// The routes of one fake server; `issues(page)` answers `api/issues/search`.
struct Server {
    version: &'static str,
    measures: Vec<Answer>,
    issues: Box<dyn Fn(usize) -> Answer>,
    newest_key: &'static str,
    pr_sha: &'static str,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            version: "10.6.0.92116",
            measures: vec![Ok(
                r#"{"component":{"key":"my:project","measures":[]}}"#.into()
            )],
            issues: Box::new(|_| page(0, 1)),
            newest_key: "AX-1",
            pr_sha: HEAD,
        }
    }
}

fn client(edition: Edition, server: Server) -> (Client<impl FnMut(&str, Auth) -> Answer>, Calls) {
    let calls: Calls = Rc::default();
    let seen = calls.clone();
    let account = Account {
        edition,
        origin: match edition {
            Edition::Server => "https://sonar.example.com".into(),
            Edition::Cloud => "https://sonarcloud.io".into(),
        },
        organization: if edition == Edition::Cloud {
            "my-org".into()
        } else {
            String::new()
        },
        secret_ref: "profile-1".into(),
    };
    let mut measures = server.measures.into_iter();
    let send = move |path: &str, _: Auth| -> Answer {
        seen.borrow_mut().push(path.to_owned());
        let route = path.split('?').next().unwrap_or_default();
        match route {
            "api/server/version" => Ok(server.version.into()),
            "api/components/show" => Ok(r#"{"component":{"organization":"my-org"}}"#.into()),
            "api/project_branches/list" => Ok(
                r#"{"branches":[{"name":"main","isMain":true},{"name":"feature/x","isMain":false}]}"#
                    .into(),
            ),
            "api/project_pull_requests/list" => Ok(format!(
                r#"{{"pullRequests":[{{"key":"42","analysisDate":"2024-01-02T03:04:05+0000","commit":{{"sha":"{}"}}}}]}}"#,
                server.pr_sha
            )),
            "api/project_analyses/search" => Ok(format!(
                r#"{{"analyses":[{{"key":"{}","date":"2024-01-02T03:04:05+0000","revision":"{HEAD}"}}]}}"#,
                server.newest_key
            )),
            "api/measures/component" => measures.next().unwrap_or(Err(Failure::Http(400))),
            "api/issues/search" => {
                let p = path
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("p="))
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(0);
                (server.issues)(p)
            }
            _ => Err(Failure::Http(404)),
        }
    };
    (Client::new(account, send), calls)
}

fn issue(n: usize) -> String {
    format!(
        r#"{{"key":"I{n:04}","rule":"rust:S1","component":"my:project:src/f{}.rs","line":{},"message":"m{n}","severity":"MAJOR","type":"CODE_SMELL","status":"OPEN"}}"#,
        n % 7,
        n + 1
    )
}

/// Page `p` of `total` issues, `PAGE_SIZE` per page.
fn page(total: usize, p: usize) -> Answer {
    let start = (p.max(1) - 1) * PAGE_SIZE;
    let rows: Vec<String> = (start..total.min(start + PAGE_SIZE)).map(issue).collect();
    Ok(format!(
        r#"{{"paging":{{"pageIndex":{p},"pageSize":{PAGE_SIZE},"total":{total}}},"issues":[{}],"components":[]}}"#,
        rows.join(",")
    ))
}

fn query(target: Target) -> Query {
    Query {
        project: "my:project".into(),
        target,
    }
}

fn branch(name: &str) -> Query {
    query(Target::Branch(name.into()))
}

fn observed() -> Analysis {
    Analysis {
        key: Some("AX-1".into()),
        date: Some("2024-01-02T03:04:05+0000".into()),
        revision: Some(HEAD.into()),
    }
}

fn issue_calls(calls: &Calls) -> Vec<String> {
    calls
        .borrow()
        .iter()
        .filter(|p| p.starts_with("api/issues/search"))
        .cloned()
        .collect()
}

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
    assert_eq!(issue_calls(&calls).len(), MAX_PAGES);
    assert_eq!(
        (report.findings.len(), report.total),
        (MAX_PAGES * PAGE_SIZE, 5_000)
    );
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
fn missing_metrics_stay_unknown_and_older_metric_sets_are_asked_after_a_400() -> Result<(), String>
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
            measures: vec![Err(Failure::Http(400)), Ok(measures.into())],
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
    assert_eq!(first.class.severity, Some(Severity::Blocker));
    assert_eq!(
        first.class.qualities().collect::<Vec<_>>(),
        [Quality::Reliability, Quality::Maintainability]
    );
    assert_eq!(first.status.as_deref(), Some("CONFIRMED"));
    assert_eq!(second.class.severity, Some(Severity::High));
    assert_eq!(
        second.class.qualities().collect::<Vec<_>>(),
        [Quality::Security]
    );
    assert_eq!(
        (second.path.as_deref(), second.line),
        (Some("src/A.java"), Some(12))
    );
    Ok(())
}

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
    let (mut c, calls) = client(Edition::Cloud, Server::default());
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
