//! The requests against a real SonarQube with projects a real scanner analyzed, all set up by
//! `ci/sonar-server.sh`, which says how to run these. They're ignored by a plain `cargo test`:
//!
//! ```sh
//! ci/sonar-server.sh 9000 sonar.env
//! set -a; . ./sonar.env; set +a
//! cargo test sonar::live -- --ignored
//! ```
use std::time::Duration;

use super::super::findings::{Metric, Quality, Severity};
use super::super::gate::{ServerGate, Stale, Verdict, evaluate};
use super::super::{Failure, Provider, Query, Target};
use super::Account;
use super::client::Client;
use super::new_code_issues::LISTED;
use super::transport::sender;

/// The findings `ci/sonar-server.sh` puts into the new code of `gitcraft:live`: one is severe
/// and in the last file, the others are alike.
const NEW: usize = 1_201;

fn var(name: &str) -> Result<String, String> {
    let key = format!("GITCRAFT_SONAR_{name}");
    std::env::var(&key).map_err(|_| format!("{key} is not set: see ci/sonar-server.sh"))
}

fn client(token: String) -> Result<Client<super::transport::Sender>, String> {
    let url = var("URL")?;
    Ok(Client::new(
        Account::server_for_tests(&url, "live"),
        sender(url, token, Duration::from_secs(15)),
    ))
}

fn branch(project: &str, name: &str) -> Query {
    Query {
        project: format!("gitcraft:{project}"),
        target: Target::Branch(name.into()),
    }
}

fn read<T>(result: Result<T, Failure>) -> Result<T, String> {
    result.map_err(|e| format!("{e:?}"))
}

#[test]
#[ignore = "needs a SonarQube: see ci/sonar-server.sh"]
fn live_gate_metrics_and_findings_are_of_the_analyzed_commit() -> Result<(), String> {
    let head = var("HEAD")?;
    let mut client = client(var("TOKEN")?)?;
    assert!(!read(client.check())?.version.is_empty());
    let query = branch("live", "main");
    let seen = read(client.quality_gate(&query))?;
    assert_eq!(seen.gate, ServerGate::Error, "{seen:?}");
    assert!(!seen.failing.is_empty());
    assert_eq!(evaluate(&seen, Some(&head)), Verdict::Failed, "{seen:?}");
    let analysis = seen.analysis.ok_or("analyzed")?;
    let report = read(client.new_code(&query, &analysis))?.ok_or("analyzed")?;
    assert!(report.consistent);
    assert_eq!(report.total, NEW);
    assert_eq!(report.findings.len(), LISTED);
    // Every metric the popup shows, also on servers that know only the older keys.
    assert_eq!(report.measure(Metric::NewReliability), Some(1_201.0));
    for known in [
        Metric::NewSecurity,
        Metric::NewMaintainability,
        Metric::NewHotspots,
        Metric::NewDuplications,
        Metric::NewLines,
        Metric::Coverage,
        Metric::Duplications,
    ] {
        assert!(
            report.measure(known).is_some(),
            "{known:?}: {:?}",
            report.measures
        );
    }
    let worst = report.findings.first().ok_or("findings")?;
    assert_eq!(worst.path.as_deref(), Some("src/zuletzt.py"), "{worst:?}");
    assert!(worst.severity >= Some(Severity::High), "{worst:?}");
    for finding in &report.findings {
        assert!(
            finding.path.is_some() && finding.line.is_some() && finding.severity.is_some(),
            "{finding:?}"
        );
        assert!(finding.qualities.contains(&Some(Quality::Reliability)));
    }
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.path.as_deref() == Some("src/Mit Leer/größe #1.py")),
        "paths arrive as they are in the repository"
    );
    Ok(())
}

#[test]
#[ignore = "needs a SonarQube: see ci/sonar-server.sh"]
fn live_queued_and_refused_analyses_are_told() -> Result<(), String> {
    let mut client = client(var("TOKEN")?)?;
    let pending = read(client.quality_gate(&branch("pending", "main")))?;
    assert!(pending.pending, "{pending:?}");
    let failed = read(client.quality_gate(&branch("failed", "main")))?;
    assert!(failed.last_task_failed, "{failed:?}");
    let first = failed.analysis.as_ref().and_then(|a| a.revision.clone());
    assert!(
        matches!(
            evaluate(&failed, first.as_deref()),
            Verdict::Stale(Stale::TaskFailed, _)
        ),
        "{failed:?}"
    );
    Ok(())
}

#[test]
#[ignore = "needs a SonarQube: see ci/sonar-server.sh"]
fn live_refusals_and_unknown_projects_are_typed() -> Result<(), String> {
    let live = branch("live", "main");
    let mut wrong = client("not-a-token".into())?;
    assert_eq!(wrong.check().err(), Some(Failure::Unauthorized));
    assert_eq!(wrong.quality_gate(&live), Err(Failure::Unauthorized));
    let mut stranger = client(var("STRANGER_TOKEN")?)?;
    read(stranger.check())?;
    assert_eq!(stranger.quality_gate(&live), Err(Failure::Forbidden));
    let mut reader = client(var("TOKEN")?)?;
    assert_eq!(
        reader.quality_gate(&branch("no-such-project", "main")),
        Err(Failure::ProjectNotFound)
    );
    // Another branch's analysis never stands in for one the server doesn't know.
    let unknown = read(reader.quality_gate(&branch("live", "no-such-branch")))?;
    assert_eq!(
        (unknown.gate, unknown.analysis),
        (ServerGate::Unknown, None)
    );
    // The Community Build analyzes no pull requests.
    let pull_request = Query {
        target: Target::PullRequest("1".into()),
        ..live
    };
    assert_eq!(
        reader.quality_gate(&pull_request),
        Err(Failure::PullRequestsUnsupported)
    );
    Ok(())
}
