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
        [6, 5, 4].map(|id| format!("repos/o/r/deployments/{id}/statuses?per_page=100")),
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
    assert!(found.partial.is_empty());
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
    assert!(matches!(found.partial.as_slice(), [why] if why.contains("20")));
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
    assert!(matches!(found.partial.as_slice(), [why] if why.contains("HTTP 403")));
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
    assert!(found.partial.is_empty());
}

/// Else a failed read of one environment would take the others' history (and rollbacks) away.
#[test]
fn a_failed_read_keeps_what_is_known_of_the_other_environments() {
    let recorded = recorded(vec![
        deployment(9, "production", None),
        deployment(8, "staging", None),
        deployment(7, "production", None),
        deployment(6, "staging", None),
        deployment(5, "staging", None),
    ]);
    let known = [deployment(6, "staging", Some(DeployState::Success))];
    let mut asked = 0;
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded, &[9, 8], &known, |_| {
        asked += 1;
        Err("HTTP 502".to_owned())
    });
    assert_eq!((asked, ids(&found)), (1, vec![6]));
    assert!(matches!(found.partial.as_slice(), [why] if why.contains("HTTP 502")));
}

/// A matrix of jobs records the same commit once each: the different one before it still shows.
#[test]
fn a_commit_deployed_several_times_in_a_row_is_listed_and_asked_about_once() {
    let same = |id, sha: &str, state| Deployment {
        sha: sha.to_owned(),
        ..deployment(id, "production", state)
    };
    for (forge, reads) in [(Forge::GitHub, 2), (Forge::GitLab, 0)] {
        let state = (forge == Forge::GitLab).then_some(DeployState::Success);
        let mut list: Vec<Deployment> = Vec::new();
        list.extend((20..30).rev().map(|id| same(id, "bbb", state)));
        list.extend((10..20).rev().map(|id| same(id, "ccc", state)));
        list.push(same(1, "bbb", state));
        let mut asked = 0;
        let found = collect(&project(forge), &recorded(list), &[29], &[], |_| {
            asked += 1;
            Ok(REPLACED.to_owned())
        });
        assert_eq!((ids(&found), asked), (vec![19, 1], reads));
        assert!(found.partial.is_empty());
    }
}

#[test]
fn failures_that_may_hide_an_earlier_success_are_told_for_each_environment() {
    let names = ["production", "staging"];
    let list = (1..=16)
        .rev()
        .map(|id| deployment(id, names[id as usize % 2], None));
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded(list.collect()), &[16, 15], &[], |_| {
        Ok(r#"[{"state":"failure"}]"#.to_owned())
    });
    assert!(found.deployments.is_empty());
    let [production, staging] = found.partial.as_slice() else {
        unreachable!("one reason each: {:?}", found.partial);
    };
    assert!(production.contains("to production"), "{production}");
    assert!(staging.contains("to staging"), "{staging}");
}

#[test]
fn deployments_of_only_the_current_commit_leave_nothing_earlier() {
    let list = (1..=3).rev().map(|id| Deployment {
        sha: "bbb".to_owned(),
        ..deployment(id, "production", Some(DeployState::Success))
    });
    let gitlab = project(Forge::GitLab);
    let found = collect(&gitlab, &recorded(list.collect()), &[3], &[], |_| {
        Err("nothing is asked".to_owned())
    });
    assert_eq!(found, Earlier::default());
}

/// Else the list would look complete though a success may lie past the ones looked at.
#[test]
fn a_cut_after_fewer_successes_than_are_listed_is_told() {
    let list = |count: u64| {
        (1..=count)
            .rev()
            .map(|id| deployment(id, "production", None))
    };
    let github = project(Forge::GitHub);
    let read = |count: u64, failed: &str| {
        collect(
            &github,
            &recorded(list(count).collect()),
            &[count],
            &[],
            |rest| {
                let state = if rest.contains(failed) {
                    "failure"
                } else {
                    "success"
                };
                Ok(format!(r#"[{{"state":"{state}"}}]"#))
            },
        )
    };
    let cut = read(9, "deployments/6/");
    assert_eq!(ids(&cut), [8, 7, 5, 4]);
    assert!(matches!(cut.partial.as_slice(), [why] if why.contains("to production")));
    let full = read(9, "deployments/none/");
    assert_eq!(ids(&full), [8, 7, 6, 5, 4]);
    assert!(full.partial.is_empty(), "as many as are listed");
    assert!(
        read(6, "deployments/3/").partial.is_empty(),
        "all looked at"
    );
}

/// Skipped, it would leave an older deployment to be taken for the one before the current.
#[test]
fn a_full_page_of_statuses_without_a_success_ends_the_environments_history() {
    let recorded = recorded(vec![
        deployment(9, "production", None),
        deployment(8, "staging", None),
        deployment(7, "production", None),
        deployment(6, "production", None),
        deployment(5, "staging", None),
    ]);
    let page = vec![r#"{"state":"in_progress"}"#; MAX_STATUSES].join(",");
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded, &[9, 8], &[], |rest| {
        Ok(if rest.contains("/7/") {
            format!("[{page}]")
        } else {
            REPLACED.to_owned()
        })
    });
    assert_eq!(ids(&found), [5], "the other environment is still read");
    assert!(matches!(found.partial.as_slice(), [why] if why.contains("100 statuses")));
}
