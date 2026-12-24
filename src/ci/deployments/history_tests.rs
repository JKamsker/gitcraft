use super::*;

fn project(forge: Forge) -> Project {
    Project {
        forge,
        host: "github.com".to_owned(),
        path: "o/r".to_owned(),
    }
}

fn deployment(id: u64, environment: &str, state: Option<DeployState>) -> Deployment {
    Deployment {
        id,
        environment: environment.to_owned(),
        sha: format!("{id:040x}"),
        state,
        ..Deployment::default()
    }
}

fn recorded(deployments: Vec<Deployment>) -> Deployments {
    Deployments {
        deployments,
        ..Deployments::default()
    }
}

fn ids(found: &Earlier) -> Vec<u64> {
    found.deployments.iter().map(|d| d.id).collect()
}

const REPLACED: &str = r#"[
    {"state":"inactive","created_at":"2026-11-05T10:00:00Z","updated_at":"2026-11-05T10:00:00Z"},
    {"state":"success","created_at":"2026-11-04T10:05:00Z","updated_at":"2026-11-04T10:05:00Z",
     "log_url":"https://github.com/o/r/actions/runs/777/job/8"},
    {"state":"in_progress","created_at":"2026-11-04T10:00:00Z"}]"#;

/// GitHub marks a replaced deployment inactive, and tools mark failed ones so as well.
#[test]
fn only_a_deployment_with_a_success_among_its_statuses_succeeded() {
    let success = Some(DeployState::Success);
    let recorded = recorded(vec![
        deployment(9, "production", Some(DeployState::Failed)),
        deployment(8, "production", success),
        deployment(7, "staging", success),
        deployment(6, "production", None),
        deployment(5, "production", None),
        deployment(4, "production", None),
        deployment(3, "production", None),
    ]);
    let mut asked = Vec::new();
    let known = [deployment(3, "production", success)];
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded, &[8, 404], &known, |rest| {
        asked.push(rest.to_owned());
        Ok(match rest {
            r if r.contains("/6/") => REPLACED,
            r if r.contains("/5/") => r#"[{"state":"inactive"},{"state":"failure"}]"#,
            _ => "[]",
        }
        .to_owned())
    });
    assert_eq!(ids(&found), [6, 3]);
    assert_eq!(
        asked,
        [6, 5, 4].map(|id| format!("repos/o/r/deployments/{id}/statuses?per_page=10")),
        "neither the known one, nor another environment's, nor newer ones"
    );
    let replaced = &found.deployments[0];
    assert_eq!(replaced.state(), DeployState::Success);
    assert_eq!(
        replaced.reported,
        crate::ci::time("2026-11-04T10:05:00Z"),
        "when it succeeded, not when it was replaced"
    );
    assert_eq!(replaced.run, Some(777));
    assert!(found.partial.is_none());
}

#[test]
fn reading_is_bounded_and_says_when_it_was_cut() {
    let names: Vec<String> = (0..6).map(|n| format!("env-{n}")).collect();
    let mut list = Vec::new();
    for round in 0..8u64 {
        for (n, name) in names.iter().enumerate() {
            list.push(deployment(100 * (8 - round) + n as u64, name, None));
        }
    }
    let current: Vec<u64> = (0..6).map(|n| 800 + n).collect();
    let mut asked = 0;
    let found = collect(
        &project(Forge::GitHub),
        &recorded(list),
        &current,
        &[],
        |_| {
            asked += 1;
            Ok(REPLACED.to_owned())
        },
    );
    assert_eq!(asked, MAX_STATUS_READS);
    assert_eq!(found.deployments.len(), MAX_STATUS_READS);
    let first = found
        .deployments
        .iter()
        .filter(|d| d.environment == "env-0");
    assert_eq!(first.count(), MAX_EARLIER, "the first environments in full");
    assert!(found.partial.is_some_and(|why| why.contains("20")));
}

#[test]
fn a_failed_read_keeps_what_was_found_and_asks_no_more() {
    let list = (1..=5).rev().map(|id| deployment(id, "production", None));
    let mut asked = 0;
    let found = collect(
        &project(Forge::GitHub),
        &recorded(list.collect()),
        &[5],
        &[],
        |_| {
            asked += 1;
            if asked == 1 {
                Ok(REPLACED.to_owned())
            } else {
                Err("HTTP 403: rate limit".to_owned())
            }
        },
    );
    assert_eq!((asked, ids(&found)), (2, vec![4]));
    assert!(found.partial.is_some_and(|why| why.contains("HTTP 403")));
}

#[test]
fn gitlab_already_told_which_succeeded() {
    let recorded = recorded(vec![
        deployment(5, "production", Some(DeployState::Success)),
        deployment(4, "production", Some(DeployState::Failed)),
        deployment(3, "production", Some(DeployState::Success)),
    ]);
    let found = collect(&project(Forge::GitLab), &recorded, &[5], &[], |_| {
        Err("nothing is asked".to_owned())
    });
    assert_eq!(ids(&found), [3]);
    assert!(found.partial.is_none());
}
