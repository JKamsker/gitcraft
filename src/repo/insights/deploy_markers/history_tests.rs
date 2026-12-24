//! Rollback detection from fixtures and a real history, and the menu that lists what was
//! deployed before.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::super::model::tests::fixture_markers;
use super::history::Past;
use super::*;
use crate::git::fixture::Repo;

const NOW: i64 = 100 * 24 * 3600;

fn deployed(id: u64, environment: &str, sha: &str) -> Deployment {
    Deployment {
        id,
        environment: environment.to_owned(),
        sha: sha.to_owned(),
        reference: "main".to_owned(),
        created: Some(NOW - (100 - id as i64) * 3600),
        ..Deployment::default()
    }
}

fn marker(environment: &str, sha: &str) -> Marker {
    Marker {
        environment: environment.to_owned(),
        deployment: deployed(99, environment, sha),
        succeeded: true,
        ..Marker::default()
    }
}

/// `a` is older than `b` when it sorts before it; an `x` isn't in the repository.
fn alphabetical(a: &str, b: &str) -> Option<bool> {
    (!a.starts_with('x') && !b.starts_with('x')).then_some(a < b)
}

fn rollbacks(shas: &[&str]) -> Vec<Option<(String, Option<bool>)>> {
    let list: Vec<Deployment> = shas.iter().map(|sha| deployed(1, "qa", sha)).collect();
    changes(&list.iter().collect::<Vec<_>>(), &[], alphabetical)
        .into_iter()
        .map(|c| c.map(|c| (c.from, c.rollback)))
        .collect()
}

#[test]
fn a_rollback_is_an_ancestor_of_the_different_commit_deployed_before() {
    let step = |from: &str, rollback| Some((from.to_owned(), rollback));
    assert_eq!(
        rollbacks(&["bbb", "ccc", "aaa"]),
        [step("ccc", Some(true)), step("aaa", Some(false)), None]
    );
    // Deployed again after a rollback: still the older commit.
    assert_eq!(
        rollbacks(&["bbb", "bbb", "ccc"]),
        [step("ccc", Some(true)), step("ccc", Some(true)), None]
    );
    assert_eq!(rollbacks(&["bbb", "bbb"]), [None, None]);
    assert_eq!(rollbacks(&["bbb", "xxx"]), [step("xxx", None), None]);
    assert!(rollbacks(&[]).is_empty());
}

/// GitLab records a manual job's deployment before it is run, GitHub one waiting for approval.
#[test]
fn deployments_that_finished_out_of_order_are_never_called_a_rollback() {
    let at = |sha: &str, reported| Deployment {
        reported,
        ..deployed(1, "qa", sha)
    };
    let told = |now, before| {
        let (now, before) = (at("aaa", now), at("bbb", before));
        let found = changes(&[&now, &before], &[], alphabetical);
        found[0].as_ref().map(|c| c.rollback)
    };
    assert_eq!(told(Some(20), Some(10)), Some(Some(true)));
    assert_eq!(told(Some(10), Some(20)), Some(None));
    assert_eq!(told(Some(10), None), Some(Some(true)));
    // Another commit's, created before or after both, finished between the two.
    let told = |list: [(&str, i64); 3], i: usize| {
        let list = list.map(|(sha, reported)| at(sha, Some(reported)));
        let found = changes(&list.iter().collect::<Vec<_>>(), &[], alphabetical);
        found[i].as_ref().map(|c| c.rollback)
    };
    assert_eq!(told([("aaa", 30), ("bbb", 10), ("ccc", 20)], 0), Some(None));
    assert_eq!(told([("ccc", 20), ("aaa", 30), ("bbb", 10)], 1), Some(None));
    let in_order = [("aaa", 30), ("bbb", 20), ("ccc", 10)];
    assert_eq!(told(in_order, 0), Some(Some(true)));
    // The same commit's in between changes nothing.
    let again = [("aaa", 30), ("aaa", 20), ("bbb", 10)];
    assert_eq!(told(again, 0), Some(Some(true)));
    // Ended in the same second as it: which came last can't be told.
    let tied = [("aaa", 30), ("bbb", 10), ("ccc", 30)];
    assert_eq!(told(tied, 0), Some(None));
}

/// b replaced a, which a job run late had put there again after c.
#[test]
fn a_repeat_left_out_of_the_list_still_tells_what_ran_in_between() {
    let at = |sha: &str, reported| Deployment {
        reported: Some(reported),
        ..deployed(1, "qa", sha)
    };
    let (now, before, first) = (at("bbb", 100), at("ccc", 50), at("aaa", 30));
    let list = [&now, &before, &first];
    let told = |late: i64| {
        let found = changes(&list, &[at("aaa", late)], alphabetical);
        found[0].as_ref().map(|c| c.rollback)
    };
    assert_eq!(told(70), Some(None));
    assert_eq!(told(20), Some(Some(true)));
}

#[test]
fn a_newer_deployment_that_was_replaced_leaves_the_rollback_unknown() {
    let past = Past {
        earlier: vec![deployed(3, "qa", "ccc")],
        replaced: Some(deployed(9, "qa", "ddd")),
        ..Past::default()
    };
    let found = placed(&deployed(5, "qa", "bbb"), past, |_| true, alphabetical);
    let change = found.change.map(|c| (c.from, c.rollback));
    assert_eq!(change, Some(("ddd".to_owned(), None)));
}

/// GitLab's records say how each ended: nothing is asked of the forge.
fn gitlab() -> Project {
    Project {
        forge: crate::forge::Forge::GitLab,
        host: "gitlab.example.invalid".to_owned(),
        path: "o/r".to_owned(),
    }
}

#[test]
fn a_real_history_tells_a_rollback_from_a_release_and_a_side_branch() -> Result<(), String> {
    let repo = Repo::new("deploy-rollback")?;
    let first = repo.commit("first", &[("a.txt", Some("1"))])?;
    let second = repo.commit("second", &[("a.txt", Some("2"))])?;
    repo.git(&["checkout", "-q", "-b", "side", &first])?;
    let side = repo.commit("side", &[("b.txt", Some("x"))])?;
    let gone = "f".repeat(40);
    let success = |id, environment: &str, sha: &str| Deployment {
        state: Some(crate::ci::deployments::DeployState::Success),
        ..deployed(id, environment, sha)
    };
    let recorded = Deployments {
        deployments: vec![
            success(24, "production", &first),
            success(23, "staging", &second),
            success(22, "hotfix", &side),
            success(21, "qa", &first),
            success(13, "production", &second),
            success(12, "production", &first),
            success(11, "staging", &first),
            success(10, "hotfix", &second),
            success(9, "qa", &gone),
            success(8, "elsewhere", &second),
        ],
        ..Deployments::default()
    };
    let current = &recorded.deployments[..4];
    let mut memory = Memory::default();
    let found = read(repo.path(), &gitlab(), &recorded, current, &mut memory);
    let told = |id| {
        let change = found.get(&id).and_then(|h: &History| h.change.as_ref());
        change.map(|c| c.rollback)
    };
    assert_eq!(
        [24, 23, 22, 21, 8].map(told),
        [
            Some(Some(true)),
            Some(Some(false)),
            Some(Some(false)),
            Some(None),
            None
        ]
    );
    let production = &found[&24].earlier;
    assert_eq!(production.len(), 2);
    assert_eq!(
        production[0].change.as_ref().map(|c| c.rollback),
        Some(Some(false)),
        "the deployment rolled back was a release"
    );
    assert!(production.iter().all(|e| e.present));
    assert!(!found[&21].earlier[0].present, "never fetched");
    // What is decided is remembered; what can't be told may be fetched by the next read.
    assert_eq!((memory.here.len(), memory.contained.len()), (3, 3));
    memory
        .contained
        .values_mut()
        .for_each(|known| *known = true);
    let again = read(repo.path(), &gitlab(), &recorded, current, &mut memory);
    let staging = again[&23].change.as_ref().map(|c| c.rollback);
    assert_eq!(staging, Some(Some(true)), "as remembered, not asked again");
    Ok(())
}

#[test]
fn environments_come_before_previews_and_unknown_ones_have_no_history() {
    let of = |environment: &str, preview, succeeded| Marker {
        preview,
        succeeded,
        ..marker(environment, "aaa")
    };
    let markers = [
        of("pr-1", true, true),
        of("production", false, true),
        of("qa", false, false),
        of("staging", false, true),
    ];
    let names: Vec<String> = subjects(&markers)
        .into_iter()
        .map(|d| d.environment)
        .collect();
    assert_eq!(names, ["production", "staging", "pr-1"]);
}

/// production went bbb, back to aaa, then ccc, ddd, and back to bbb; older ones weren't read.
fn rolled_back() -> Marker {
    let mut m = marker("production", "bbbbbbbbbb");
    let earlier = ["dddddddddd", "cccccccccc", "aaaaaaaaaa", "bbbbbbbbbb"];
    let past = Past {
        earlier: earlier
            .iter()
            .zip([9, 8, 7, 6])
            .map(|(sha, id)| deployed(id, "production", sha))
            .collect(),
        cut: true,
        ..Past::default()
    };
    let here = |sha: &str| !sha.starts_with('c');
    m.history = Some(placed(&m.deployment, past, here, alphabetical));
    m
}

#[test]
fn the_tooltip_flags_the_rollback_and_lists_the_latest_earlier_deployments() {
    crate::i18n::set_language("en-US");
    let m = rolled_back();
    let line = rollback_line(&m).unwrap_or_default();
    assert!(line.starts_with("Rollback: dddddddd"), "{line}");
    let listed = lines(&m, NOW);
    assert_eq!(listed.len(), 2 + MAX_IN_TOOLTIP, "{listed:?}");
    assert!(listed[1].contains("dddddddd from main, "), "{listed:?}");
    assert!(!listed[1].contains("rollback"), "{listed:?}");
    assert!(listed[3].contains("(rollback from bbbbbbbb)"), "{listed:?}");
    assert!(listed[4].contains("1 more"), "{listed:?}");
    let earlier = m.history.map(|h| h.earlier).unwrap_or_default();
    let mut unsure = earlier[2].clone();
    unsure.change.iter_mut().for_each(|c| c.rollback = None);
    let says = entry(&unsure, true, NOW);
    assert!(says.contains("can't tell"), "{says}");
    // The oldest one read: whether it was a rollback isn't claimed either way.
    let says = entry(&earlier[3], true, NOW);
    assert!(says.contains("wasn't read"), "{says}");
    let says = entry(&earlier[3], false, NOW);
    assert!(!says.contains("wasn't read"), "{says}");
    // A release says nothing; one that can't be told says so.
    let mut other = marker("production", "bbbbbbbbbb");
    assert_eq!(rollback_line(&other), None);
    assert!(lines(&other, NOW)[0].contains("haven't been read yet"));
    let change = |rollback| {
        Some(History {
            change: Some(Change {
                from: "aaaaaaaaaa".into(),
                rollback,
            }),
            ..History::default()
        })
    };
    other.history = change(Some(false));
    assert_eq!(rollback_line(&other), None);
    other.history = change(None);
    assert!(rollback_line(&other).is_some_and(|l| l.starts_with("Can't tell")));
    assert!(lines(&other, NOW)[0].contains("among those read"));
    other.preview = true;
    assert!(lines(&other, NOW).is_empty());
    other.succeeded = false;
    assert!(lines(&other, NOW).is_empty());
}

#[test]
fn the_menu_selects_an_earlier_deployments_commit_when_it_is_here() {
    crate::i18n::set_language("en-US");
    let mut h = Harness::builder().with_size([900.0, 500.0]).build_ui_state(
        |ui, (m, acts): &mut (Marker, Vec<Action>)| {
            // The group is a submenu: it opens from a menu, as the pill's does.
            egui::containers::menu::MenuButton::new("Pill").ui(ui, |ui| menu(ui, m, NOW, acts));
        },
        (rolled_back(), Vec::new()),
    );
    h.get_by_label("Pill").click();
    h.run_steps(3);
    h.get_by_label_contains("Earlier deployments").click();
    h.run_steps(3);
    let missing = h.get_by_label_contains("cccccccc from main");
    assert!(
        missing.accesskit_node().is_disabled(),
        "its commit isn't in this repository"
    );
    h.get_by_label_contains("aaaaaaaa from main").click();
    h.run_steps(2);
    let acts = &h.state().1;
    assert!(matches!(acts.as_slice(), [Action::SelectHash(sha)] if sha == "aaaaaaaaaa"));
}

#[test]
fn a_marker_without_earlier_deployments_has_no_menu_of_them() {
    let mut h = Harness::new_ui(|ui| {
        for m in fixture_markers() {
            menu(ui, &m, NOW, &mut Vec::new());
        }
    });
    h.run_steps(2);
    let label = text("graph-deployments-menu-history");
    assert!(h.query_by_label_contains(label).is_none());
}
