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

fn ids(past: &Past) -> Vec<u64> {
    past.earlier.iter().map(|d| d.id).collect()
}

/// A reading with nothing remembered.
fn first(
    project: &Project,
    recorded: &Deployments,
    current: &[u64],
    api: impl FnMut(&str) -> Result<String, String>,
) -> Vec<Past> {
    collect(project, recorded, current, &mut Memory::default(), api)
}

fn remembered(deployments: &[Deployment]) -> Memory {
    Memory {
        succeeded: deployments.iter().map(|d| (d.id, d.clone())).collect(),
        ..Memory::default()
    }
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
    let known = deployment(3, "production", success);
    let gone = deployment(1, "production", success);
    let mut memory = remembered(&[known, gone]);
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded, &[8, 404], &mut memory, |rest| {
        asked.push(rest.to_owned());
        Ok(match rest {
            r if r.contains("/6/") => REPLACED,
            r if r.contains("/5/") => r#"[{"state":"inactive"},{"state":"failure"}]"#,
            _ => "[]",
        }
        .to_owned())
    });
    let [past] = found.as_slice() else {
        unreachable!("one environment's: {found:?}");
    };
    assert_eq!((past.current, ids(past)), (8, vec![6, 3]));
    assert_eq!(
        asked,
        [6, 5, 4].map(|id| format!("repos/o/r/deployments/{id}/statuses?per_page=100")),
        "neither the known one, nor another environment's, nor newer ones"
    );
    let replaced = &past.earlier[0];
    assert_eq!(replaced.state(), DeployState::Success);
    assert_eq!(
        replaced.reported,
        crate::ci::time("2026-11-04T10:05:00Z"),
        "when it succeeded, not when it was replaced"
    );
    assert_eq!(replaced.run, Some(777));
    assert!(past.why.is_none() && !past.cut);
    // None of them is asked about again, but one that may still succeed.
    let ids: Vec<u64> = memory.succeeded.keys().copied().collect();
    assert_eq!(ids.len(), 2, "one no longer listed is forgotten: {ids:?}");
    let mut asked = Vec::new();
    collect(&github, &recorded, &[8], &mut memory, |rest| {
        asked.push(rest.contains("/5/") || rest.contains("/4/"));
        Ok("[]".to_owned())
    });
    assert_eq!(asked, [true, true], "neither says when it ended");
}

#[test]
fn a_deployment_that_failed_long_ago_is_not_asked_about_again() {
    let recorded = recorded(vec![
        deployment(3, "production", None),
        deployment(2, "production", None),
        deployment(1, "production", None),
    ]);
    let github = project(Forge::GitHub);
    let mut memory = Memory::default();
    let mut asked = Vec::new();
    for _ in 0..2 {
        collect(&github, &recorded, &[3], &mut memory, |rest| {
            asked.push(if rest.contains("/2/") { 2 } else { 1 });
            // The older one failed just now: a retry may still turn it into a success.
            let at = if rest.contains("/2/") { 2020 } else { 2999 };
            Ok(format!(
                r#"[{{"state":"failure","created_at":"{at}-01-01T00:00:00Z"}}]"#
            ))
        });
    }
    assert_eq!(asked, [2, 1, 1]);
}

/// Its commit may have run there just before the current one was deployed again.
#[test]
fn a_newer_deployment_that_was_replaced_is_told() {
    let recorded = |state| {
        recorded(vec![
            deployment(4, "production", Some(state)),
            deployment(3, "staging", Some(DeployState::Inactive)),
            deployment(2, "production", Some(DeployState::Success)),
        ])
    };
    let github = project(Forge::GitHub);
    let read = |state| {
        let found = first(&github, &recorded(state), &[2], |_| Ok("[]".to_owned()));
        found[0].replaced.as_ref().map(|d| d.id)
    };
    assert_eq!(read(DeployState::Inactive), Some(4));
    assert_eq!(read(DeployState::Failed), None);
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
    let found = first(&project(Forge::GitHub), &recorded(list), &current, |_| {
        asked += 1;
        Ok(REPLACED.to_owned())
    });
    assert_eq!(asked, MAX_STATUS_READS);
    let counts: Vec<usize> = found.iter().map(|p| p.earlier.len()).collect();
    assert_eq!(counts, [5, 5, 5, 5, 0, 0], "the first environments in full");
    assert!(found.iter().all(|p| p.cut), "each has older ones");
    let told = |p: &Past| p.why.as_ref().is_some_and(|why| why.contains("20"));
    let told: Vec<bool> = found.iter().map(told).collect();
    assert_eq!(told, [false, false, false, false, true, true]);
}

#[test]
fn a_failed_read_keeps_what_was_found_and_asks_no_more() {
    let list = (1..=5).rev().map(|id| deployment(id, "production", None));
    let mut asked = 0;
    let github = project(Forge::GitHub);
    let found = first(&github, &recorded(list.collect()), &[5], |_| {
        asked += 1;
        if asked == 1 {
            Ok(REPLACED.to_owned())
        } else {
            Err("HTTP 403: rate limit".to_owned())
        }
    });
    assert_eq!((asked, ids(&found[0])), (2, vec![4]));
    let why = found[0].why.clone().unwrap_or_default();
    assert!(found[0].cut && why.contains("HTTP 403"), "{why}");
}

#[test]
fn gitlab_already_told_which_succeeded() {
    let recorded = recorded(vec![
        deployment(5, "production", Some(DeployState::Success)),
        deployment(4, "production", Some(DeployState::Failed)),
        deployment(3, "production", Some(DeployState::Success)),
    ]);
    let found = first(&project(Forge::GitLab), &recorded, &[5], |_| {
        Err("nothing is asked".to_owned())
    });
    assert_eq!(ids(&found[0]), [3]);
    assert!(found[0].why.is_none() && !found[0].cut);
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
    let mut memory = remembered(&[deployment(6, "staging", Some(DeployState::Success))]);
    let mut asked = 0;
    let github = project(Forge::GitHub);
    let found = collect(&github, &recorded, &[9, 8], &mut memory, |_| {
        asked += 1;
        Err("HTTP 502".to_owned())
    });
    assert_eq!(
        (asked, ids(&found[0]), ids(&found[1])),
        (1, vec![], vec![6])
    );
    let told = |p: &Past| p.why.as_ref().is_some_and(|why| why.contains("HTTP 502"));
    assert!(found.iter().all(told), "{found:?}");
    assert!(memory.succeeded.contains_key(&6), "still known");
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
        let found = first(&project(forge), &recorded(list), &[29], |_| {
            asked += 1;
            Ok(REPLACED.to_owned())
        });
        assert_eq!((ids(&found[0]), asked), (vec![19, 1], reads));
        assert!(found[0].why.is_none() && !found[0].cut);
        // GitLab said when each of the others finished.
        let repeats = if reads == 0 { 9 + 9 } else { 0 };
        assert_eq!(found[0].repeats.len(), repeats);
    }
}

#[test]
fn failures_that_may_hide_an_earlier_success_are_told_for_each_environment() {
    let names = ["production", "staging"];
    let list = (1..=16)
        .rev()
        .map(|id| deployment(id, names[id as usize % 2], None));
    let github = project(Forge::GitHub);
    let found = first(&github, &recorded(list.collect()), &[16, 15], |_| {
        Ok(r#"[{"state":"failure"}]"#.to_owned())
    });
    assert_eq!(found.len(), 2);
    for past in found {
        assert!(past.earlier.is_empty() && past.cut);
        assert!(past.why.is_some_and(|why| why.contains("only 5")));
    }
}

#[test]
fn deployments_of_only_the_current_commit_leave_nothing_earlier() {
    let list = (1..=3).rev().map(|id| Deployment {
        sha: "bbb".to_owned(),
        ..deployment(id, "production", Some(DeployState::Success))
    });
    let gitlab = project(Forge::GitLab);
    let found = first(&gitlab, &recorded(list.collect()), &[3], |_| {
        Err("nothing is asked".to_owned())
    });
    assert!(found[0].earlier.is_empty() && !found[0].cut);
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
        let recorded = recorded(list(count).collect());
        let mut found = first(&github, &recorded, &[count], |rest| {
            let failed = rest.contains(failed);
            let state = if failed { "failure" } else { "success" };
            Ok(format!(r#"[{{"state":"{state}"}}]"#))
        });
        found.remove(0)
    };
    let cut = read(9, "deployments/6/");
    assert_eq!(ids(&cut), [8, 7, 5, 4]);
    assert!(cut.cut && cut.why.is_some());
    let full = read(9, "deployments/none/");
    assert_eq!(ids(&full), [8, 7, 6, 5, 4]);
    assert!(
        full.cut && full.why.is_none(),
        "as many as are listed: older ones aren't missed"
    );
    let all = read(6, "deployments/3/");
    assert!(!all.cut && all.why.is_none(), "all looked at");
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
    let found = first(&github, &recorded, &[9, 8], |rest| {
        Ok(if rest.contains("/7/") {
            format!("[{page}]")
        } else {
            REPLACED.to_owned()
        })
    });
    let [production, staging] = found.as_slice() else {
        unreachable!("two environments: {found:?}");
    };
    assert!(production.earlier.is_empty() && production.cut);
    let why = production.why.clone().unwrap_or_default();
    assert!(why.contains("100 statuses"), "{why}");
    assert_eq!(ids(staging), [5], "the other environment is still read");
    assert!(staging.why.is_none());
}
