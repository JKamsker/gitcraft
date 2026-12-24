//! From a click in the popup to the server and back: what the background jobs do is done here
//! too, against a fake server.
use std::cell::Cell;
use std::rc::Rc;

use egui_kittest::{Harness, kittest::Queryable};

use super::fake_server::{self, Fake};
use super::popup_tests::{Popup, chip, popup, shows, text};
use super::tab_tests::{connected, passed_answer};
use super::*;
use crate::analysis::cache::{Saved, test_folder};
use crate::repo::diff::findings::Status;
use crate::repo::{DiffKey, DiffView};

/// Does the oldest background job there is, and paints its answer.
fn work(h: &mut Harness<'_, Popup>) {
    assert!(!h.state().jobs.is_empty(), "nothing was submitted");
    let job = h.state_mut().jobs.remove(0);
    let ctx = h.ctx.clone();
    h.state_mut().tab.handle(job(), &ctx);
    h.run_steps(3);
}

fn click(h: &mut Harness<'_, Popup>, id: &'static str) {
    h.get_by_label(text(id)).click();
    h.run_steps(3);
}

/// A server on which the gate passes, and how often its findings were read.
fn passing(connection: &crate::connections::Context) -> Fake {
    Fake::new(
        passed_answer(connection).result,
        &Rc::<Cell<usize>>::default(),
    )
}

/// A diff whose marks were worked out.
fn marked(tab: &mut RepoTab) {
    let mut view = DiffView::new(DiffKey::Commit {
        hash: tab.refs.head.clone(),
        path: "src/lib.rs".into(),
    });
    view.findings
        .settle(1, 1, &tab.refs.head, Status::Unavailable);
    tab.diff = Some(view);
}

/// Whether the diff shows something of the gate, and whether that is up to date.
fn marks(h: &Harness<'_, Popup>) -> Option<(bool, bool)> {
    let view = h.state().tab.diff.as_ref()?;
    Some((view.findings.status().is_some(), view.findings.settled()))
}

#[test]
fn refresh_reads_everything_and_cancel_stops_the_read_itself() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    let fake = passing(&connection);
    let _server = fake_server::set(fake.clone());
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        marked(&mut h.state_mut().tab);
        work(&mut h);
        assert!(shows(&h, &chip("analysis-gate-passed")));
        assert_eq!(fake.reads.get(), 1);
        assert_eq!(marks(&h), Some((true, false)), "worked out again");
        // The regular read of the same analysis reuses its findings.
        h.state_mut().tab.quality_gate.schedule.next = None;
        h.run_steps(2);
        work(&mut h);
        assert_eq!(fake.reads.get(), 1);
        h.get_by_label(&chip("analysis-gate-passed")).click();
        h.run_steps(3);
        click(&mut h, "analysis-gate-refresh");
        work(&mut h);
        assert_eq!(fake.reads.get(), 2, "a refresh reuses nothing");
        assert!(!fake.stopped.get());
        click(&mut h, "analysis-gate-refresh");
        // A second click on the same spot is not one on Cancel.
        h.get_by_label(text("analysis-gate-refresh")).click();
        h.run_steps(3);
        assert!(shows(&h, text("analysis-gate-reading")));
        click(&mut h, "analysis-gate-cancel");
        work(&mut h);
        assert!(fake.stopped.get(), "the job itself is told to stop");
        assert!(shows(&h, &chip("analysis-gate-passed")), "the last answer");
        assert!(h.state().jobs.is_empty());
    });
}

#[test]
fn marks_of_another_branch_or_binding_go_at_once() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        marked(&mut h.state_mut().tab);
        h.run_steps(2);
        assert_eq!(marks(&h), Some((true, true)));
        // Another branch at the very same commit.
        h.state_mut().tab.refs.current = Some("feature/x".into());
        h.run_steps(2);
        assert_eq!(marks(&h), Some((false, false)));
        marked(&mut h.state_mut().tab);
        h.get_by_label(&chip("analysis-gate-checking")).click();
        h.run_steps(3);
        click(&mut h, "analysis-binding-remove");
        assert_eq!(marks(&h), Some((false, false)));
    });
}

#[test]
fn another_token_starts_from_nothing() {
    let folder = std::env::temp_dir().join(format!(
        "gitcraft-quality-gate-token-{}",
        std::process::id()
    ));
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    let _folder = test_folder::set(&folder);
    let fake = passing(&connection);
    let _server = fake_server::set(fake.clone());
    let files = || std::fs::read_dir(&folder).map_or(0, Iterator::count);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        while !h.state().jobs.is_empty() {
            work(&mut h);
        }
        assert!(shows(&h, &chip("analysis-gate-passed")));
        assert_eq!(files(), 1);
        marked(&mut h.state_mut().tab);
        // A read with the token before is on its way, and one looked on this computer.
        h.state_mut().tab.quality_gate.schedule.next = None;
        h.run_steps(2);
        assert_eq!(h.state().jobs.len(), 1);
        let before = Store::user();
        before.clear();
        assert_eq!(files(), 0);
        h.run_steps(2);
        assert!(!shows(&h, &chip("analysis-gate-passed")));
        assert_eq!(marks(&h), Some((false, false)));
        let Answer {
            query,
            connection: identity,
            result,
            ..
        } = passed_answer(&connection);
        if let Ok(observation) = result {
            let now = crate::git::now();
            before.save(&Saved::new(identity, query, observation, now, None));
        }
        work(&mut h);
        assert_eq!(files(), 0, "what the token before read is not kept");
        assert!(!shows(&h, &chip("analysis-gate-passed")));
        while !h.state().jobs.is_empty() {
            work(&mut h);
        }
        assert!(shows(&h, &chip("analysis-gate-passed")), "read again");
        assert_eq!((fake.reads.get(), files()), (2, 1));
    });
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_backoff_names_its_failure_for_every_branch_until_a_refresh() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    let mut fake = passing(&connection);
    fake.gate = Err(Failure::Timeout);
    let _server = fake_server::set(fake);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        work(&mut h);
        h.state_mut().tab.refs.current = Some("feature/x".into());
        h.run_steps(2);
        assert!(h.state().jobs.is_empty(), "the server gets its pause");
        h.get_by_label(&chip("analysis-gate-unavailable")).click();
        h.run_steps(3);
        assert!(shows(&h, &Failure::Timeout.text()));
        click(&mut h, "analysis-gate-refresh");
        assert!(shows(&h, &chip("analysis-gate-checking")));
        assert_eq!(h.state().jobs.len(), 1);
    });
}
