//! The toolbar's chip and its popup, headless: refresh, cancel, a server that does not answer,
//! and the last known result, with the background jobs recorded instead of run.
use egui_kittest::{Harness, kittest::Queryable};

use super::read::Answer;
use super::tab_tests::{NEXT, connected, passed_answer, tab};
use super::*;
use crate::analysis::cache::{Saved, Store, test_folder};
use crate::connections::Context;
use crate::repo::{Msg, messages};

type Job = Box<dyn FnOnce() -> Msg + Send>;

pub(super) struct Popup {
    pub tab: RepoTab,
    /// The jobs submitted, in order.
    pub jobs: Vec<Job>,
}

pub(super) fn text(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

pub(super) fn chip(state: &'static str) -> String {
    crate::i18n::message("analysis-gate-chip", &[("state", text(state).into())])
}

/// A tab of `main` at `HEAD` painting its chip in a window of its own.
pub(super) fn popup(connection: &Context) -> Harness<'static, Popup> {
    let connection = connection.clone();
    let mut placed = false;
    let state = Popup {
        tab: RepoTab::new_deferred("/nonexistent/popup".into(), &egui::Context::default()),
        jobs: Vec::new(),
    };
    Harness::builder().with_size([900.0, 900.0]).build_ui_state(
        move |ui, state: &mut Popup| {
            if !placed {
                // The binding is stored in the window's own context.
                crate::theme::install_fonts(ui.ctx());
                let answer = state.tab.quality_gate.answer.take();
                state.tab = tab(ui.ctx(), &connection);
                state.tab.quality_gate.answer = answer;
                placed = true;
                return;
            }
            let mut acts = Vec::new();
            let ((), jobs) = messages::record_jobs(|| {
                egui::CentralPanel::default()
                    .show(ui, |ui| state.tab.quality_gate_chip(ui, &mut acts));
            });
            state.jobs.extend(jobs);
            crate::a11y::end_frame(ui.ctx());
        },
        state,
    )
}

pub(super) fn shows(h: &Harness<'_, Popup>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

/// Answers the read on its way with `result`, and paints it.
fn answer(h: &mut Harness<'_, Popup>, connection: &Context, result: Result<(), Failure>) {
    let gate = &mut h.state_mut().tab.quality_gate;
    let number = gate.requests;
    let mut answer = passed_answer(connection);
    if let Some(loading) = &gate.loading {
        answer.head = loading.wanted.head.clone();
    }
    if let Err(failure) = result {
        answer.result = Err(failure);
    }
    gate.arrived(number, answer);
    h.run_steps(3);
}

#[test]
fn a_read_can_be_cancelled_and_asked_for_again() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        assert_eq!(h.state().jobs.len(), 1, "read as soon as it is shown");
        h.get_by_label(&chip("analysis-gate-checking")).click();
        h.run_steps(3);
        assert!(shows(&h, text("analysis-gate-reading")));
        h.get_by_label(text("analysis-gate-cancel")).click();
        h.run_steps(3);
        assert!(shows(&h, &Failure::Cancelled.text()));
        assert!(shows(&h, &chip("analysis-gate-unavailable")));
        assert!(!shows(&h, text("analysis-gate-reading")));
        // The request under way ends: nothing is read again by itself.
        answer(&mut h, &connection, Err(Failure::Cancelled));
        assert_eq!(h.state().jobs.len(), 1);
        h.get_by_label(text("analysis-gate-refresh")).click();
        h.run_steps(3);
        assert_eq!(h.state().jobs.len(), 2);
        // Refresh again while the cancelled read winds down: asked now, read when it ended.
        h.get_by_label(text("analysis-gate-cancel")).click();
        h.run_steps(3);
        h.get_by_label(text("analysis-gate-refresh")).click();
        h.run_steps(3);
        assert_eq!(h.state().jobs.len(), 2, "never two reads at once");
        assert!(shows(&h, text("analysis-gate-reading")));
        answer(&mut h, &connection, Err(Failure::Cancelled));
        assert_eq!(h.state().jobs.len(), 3);
        answer(&mut h, &connection, Ok(()));
        assert!(shows(&h, &chip("analysis-gate-passed")));
    });
}

#[test]
fn a_moved_head_replaces_the_read_on_its_way() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        let stopped = |h: &Harness<'_, Popup>| {
            let loading = h.state().tab.quality_gate.loading.as_ref();
            loading.map(|l| l.cancel.is_cancelled())
        };
        assert_eq!(stopped(&h), Some(false));
        h.state_mut().tab.refs.head = NEXT.into();
        h.run_steps(3);
        assert_eq!(stopped(&h), Some(true));
        assert_eq!(h.state().jobs.len(), 1);
        answer(&mut h, &connection, Err(Failure::Cancelled));
        assert_eq!(h.state().jobs.len(), 2, "read again for the new commit");
        assert_eq!(stopped(&h), Some(false));
    });
}

#[test]
fn a_timeout_is_unavailable_and_names_the_last_result_without_claiming_it() {
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(3);
        answer(&mut h, &connection, Ok(()));
        h.get_by_label(&chip("analysis-gate-passed")).click();
        h.run_steps(3);
        h.get_by_label(text("analysis-gate-refresh")).click();
        h.run_steps(3);
        assert!(
            shows(&h, &chip("analysis-gate-passed")),
            "still what the server last said, while it is asked again"
        );
        answer(&mut h, &connection, Err(Failure::Timeout));
        assert!(shows(&h, &chip("analysis-gate-unavailable")));
        assert!(!shows(&h, &chip("analysis-gate-passed")));
        assert!(shows(&h, &Failure::Timeout.text()));
        let last = crate::i18n::message(
            "analysis-gate-last-known",
            &[
                ("when", crate::git::relative_time(0, 0).into()),
                ("reported", text("analysis-gate-passed").into()),
                ("commit", "be6c75b8".into()),
            ],
        );
        assert!(shows(&h, &last), "{last}");
        // The backoff, not every frame, decides when it is read again.
        assert_eq!(h.state().jobs.len(), 2);
        assert!(h.state().tab.quality_gate.schedule.not_before.is_some());
    });
}

#[test]
fn a_restart_shows_the_saved_result_as_last_known_until_the_server_answers() {
    let folder = std::env::temp_dir().join(format!(
        "gitcraft-quality-gate-popup-{}",
        std::process::id()
    ));
    let connection = connected();
    let _online = crate::network::test_pause::set(None);
    let _folder = test_folder::set(&folder);
    let Answer {
        query,
        connection: identity,
        result,
        ..
    } = passed_answer(&connection);
    if let Ok(observation) = result {
        let read = crate::git::now() - 7_200;
        Store::user().save(&Saved::new(identity, query, observation, read, None));
    }
    connection.run(|| {
        let mut h = popup(&connection);
        h.run_steps(2);
        // One job looks on this computer, one clears expired results, one asks the server.
        assert_eq!(h.state().jobs.len(), 3);
        let restore = h.state_mut().jobs.remove(0);
        let ctx = h.ctx.clone();
        h.state_mut().tab.handle(restore(), &ctx);
        h.get_by_label(&chip("analysis-gate-checking")).click();
        h.run_steps(3);
        let now = crate::git::now();
        let last = crate::i18n::message(
            "analysis-gate-last-known",
            &[
                ("when", crate::git::relative_time(now - 7_200, now).into()),
                ("reported", text("analysis-gate-passed").into()),
                ("commit", "be6c75b8".into()),
            ],
        );
        assert!(shows(&h, &last), "{last}");
        assert!(!shows(&h, &chip("analysis-gate-passed")));
        answer(&mut h, &connection, Ok(()));
        assert!(shows(&h, &chip("analysis-gate-passed")));
        assert!(!shows(&h, &last), "a current answer replaces it");
        // Removing the binding forgets it on this computer too.
        h.get_by_label(text("analysis-binding-remove")).click();
        h.run_steps(3);
        assert!(shows(&h, &chip("analysis-gate-unbound")));
        assert_eq!(h.state().jobs.len(), 3);
        if let Some(forget) = h.state_mut().jobs.pop() {
            forget();
        }
        assert_eq!(std::fs::read_dir(&folder).map_or(0, Iterator::count), 0);
    });
    let _ = std::fs::remove_dir_all(&folder);
}
