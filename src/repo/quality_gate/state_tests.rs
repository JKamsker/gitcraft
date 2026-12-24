//! What a tab keeps across branch switches, failures, cancellation and restarts.
use super::*;
use crate::analysis::Target;
use crate::analysis::gate::{Analysis, Observation, ServerGate};

const HEAD: &str = "be6c75b85da526349c44e3978374c95e0b80a96d";

fn query(name: &str) -> Query {
    Query {
        project: "p".into(),
        target: Target::Branch(name.into()),
    }
}

fn wanted(name: &str) -> Wanted {
    Wanted {
        query: query(name),
        connection: "c".into(),
        head: HEAD.into(),
    }
}

fn observation(name: &str) -> Observation {
    Observation {
        target: Target::Branch(name.into()),
        gate: ServerGate::Ok,
        analysis: Some(Analysis {
            key: Some(format!("AX-{name}")),
            date: None,
            revision: Some(HEAD.into()),
        }),
        pending: false,
        last_task_failed: false,
        failing: Vec::new(),
        dashboard: String::new(),
    }
}

fn answer(name: &str, result: Result<Observation, Failure>) -> Answer {
    Answer {
        query: query(name),
        connection: "c".into(),
        head: HEAD.into(),
        result,
        report: None,
        at: Instant::now(),
    }
}

/// Reads `name` with `result`; whether what is shown may have changed.
fn arrive(state: &mut State, name: &str, result: Result<Observation, Failure>) -> bool {
    let number = state.start(wanted(name), Cancellation::default());
    state.arrived(number, answer(name, result))
}

fn good(state: &mut State, name: &str) -> bool {
    arrive(state, name, Ok(observation(name)))
}

#[test]
fn switching_back_to_a_branch_shows_its_answer_until_it_is_old() {
    let mut state = State::default();
    assert!(good(&mut state, "main"));
    assert!(good(&mut state, "feature"));
    let main = state.current(&query("main"), "c");
    assert!(main.is_some_and(|a| a.result == Ok(observation("main"))));
    assert!(state.current(&query("main"), "another").is_none());
    let now = Instant::now();
    assert!(!state.outdated(&wanted("main"), now), "read moments ago");
    assert!(state.outdated(&wanted("main"), now + REFRESH));
    assert!(state.outdated(&wanted("never read"), now));
    let moved = Wanted {
        head: "elsewhere".into(),
        ..wanted("main")
    };
    assert!(state.outdated(&moved, now));
    // The window looks again when that answer gets old, not only at the other branch's turn.
    let read = state.current(&query("main"), "c").map(|a| a.at);
    assert_eq!(
        state.next_look(&wanted("main")),
        read.map(|at| at + REFRESH)
    );
    assert_eq!(state.next_look(&wanted("feature")), state.schedule.next);
    // A rate limit's wait is never cut short.
    let limit = Failure::RateLimited(Some(900));
    arrive(&mut state, "other", Err(limit));
    assert!(state.schedule.not_before.is_some());
    assert_eq!(state.next_look(&wanted("main")), state.schedule.not_before);
}

#[test]
fn after_a_failed_read_the_earlier_result_is_only_the_last_known_one() {
    let mut state = State::default();
    good(&mut state, "main");
    assert!(arrive(&mut state, "main", Err(Failure::Timeout)));
    let shown = |state: &State| state.current(&query("main"), "c").map(|a| a.result.clone());
    assert_eq!(shown(&state), Some(Err(Failure::Timeout)));
    assert!(state.known(&query("main"), "c").is_some());
    // Nor does it come back as an answer through a switch to another branch.
    good(&mut state, "feature");
    assert_eq!(shown(&state), None);
    assert!(state.known(&query("main"), "c").is_some());
    // While a new analysis runs, the earlier result is as doubtful.
    good(&mut state, "main");
    let pending = Observation {
        pending: true,
        ..observation("main")
    };
    arrive(&mut state, "main", Ok(pending));
    good(&mut state, "feature");
    assert_eq!(shown(&state), None);
    // Access revoked: nothing is known any more.
    arrive(&mut state, "main", Err(Failure::Forbidden));
    assert!(state.known(&query("main"), "c").is_none());
}

#[test]
fn a_tab_keeps_the_results_of_a_few_queries_only() {
    let mut state = State::default();
    for n in 0..KEPT + 3 {
        good(&mut state, &format!("b{n}"));
    }
    assert_eq!(state.kept.len(), KEPT);
    assert!(state.known(&query("b2"), "c").is_none());
    assert!(state.known(&query("b3"), "c").is_some());
}

#[test]
fn results_of_an_earlier_run_are_never_the_answer() {
    let mut state = State::default();
    let saved = |read| Saved::new("c".into(), query("main"), observation("main"), read, None);
    state.restore(saved(1));
    assert!(state.known(&query("main"), "c").is_some());
    assert!(state.current(&query("main"), "c").is_none());
    assert!(state.outdated(&wanted("main"), Instant::now()));
    // What this run read is newer than what the disk had.
    good(&mut state, "main");
    state.restore(saved(2));
    assert!(state.known(&query("main"), "c").is_some_and(|s| s.read > 2));
    // Nor does a slow disk bring back what the server has just refused.
    let mut state = State::default();
    arrive(&mut state, "main", Err(Failure::Unauthorized));
    state.restore(saved(1));
    assert!(state.known(&query("main"), "c").is_none());
}

#[test]
fn a_read_the_checkout_moved_on_from_is_stopped_and_its_answer_dropped() {
    let mut state = State::default();
    let cancel = Cancellation::default();
    let number = state.start(wanted("main"), cancel.clone());
    assert!(!state.slot(Some(&wanted("main"))), "one read at a time");
    assert!(!cancel.is_cancelled() && state.reading());
    // The new one waits for the request under way, so that reads never pile up.
    assert!(!state.slot(Some(&wanted("feature"))));
    assert!(cancel.is_cancelled() && !state.reading());
    assert!(!state.arrived(number, answer("main", Err(Failure::Cancelled))));
    assert!(state.answer.is_none() && state.schedule.not_before.is_none());
    assert!(state.slot(Some(&wanted("feature"))));
    // A rate limit counts although the read was stopped.
    let cancel = Cancellation::default();
    let number = state.start(wanted("main"), cancel.clone());
    state.slot(None);
    assert!(cancel.is_cancelled(), "no branch, or no binding");
    state.arrived(number, answer("main", Err(Failure::RateLimited(Some(600)))));
    assert!(state.answer.is_none() && state.schedule.not_before.is_some());
}

#[test]
fn cancelling_holds_off_the_same_read_only_and_keeps_the_last_answer() {
    let mut state = State::default();
    good(&mut state, "main");
    let cancel = Cancellation::default();
    let number = state.start(wanted("main"), cancel.clone());
    state.cancel(wanted("main"));
    assert!(cancel.is_cancelled() && !state.reading());
    let now = Instant::now();
    assert!(state.held(&wanted("main"), now).is_some());
    assert!(state.held(&wanted("feature"), now).is_none());
    assert!(state.held(&wanted("main"), now + REFRESH).is_none());
    state.arrived(number, answer("main", Err(Failure::Cancelled)));
    let kept = state.current(&query("main"), "c");
    assert!(kept.is_some_and(|a| a.result.is_ok()));
    state.start(wanted("main"), Cancellation::default());
    assert!(state.held(&wanted("main"), now).is_none(), "asked again");
}

#[test]
fn only_a_different_answer_changes_what_is_shown() {
    let mut state = State::default();
    assert!(good(&mut state, "main"));
    assert!(
        !good(&mut state, "main"),
        "the same gate of the same analysis"
    );
    let failed = Observation {
        gate: ServerGate::Error,
        ..observation("main")
    };
    assert!(arrive(&mut state, "main", Ok(failed)));
    assert!(state.follow(Some((&query("main"), "c"))));
    assert!(!state.follow(Some((&query("main"), "c"))));
    assert!(state.follow(Some((&query("feature"), "c"))));
    assert!(state.follow(None));
    assert!(!state.follow(None));
}

#[test]
fn a_changed_binding_forgets_everything_and_takes_no_late_answer() {
    let mut state = State::default();
    good(&mut state, "main");
    let cancel = Cancellation::default();
    let late = state.start(wanted("main"), cancel.clone());
    state.reset();
    assert!(cancel.is_cancelled());
    assert!(state.known(&query("main"), "c").is_none());
    let next = state.start(wanted("main"), Cancellation::default());
    assert_ne!(late, next);
    assert!(!state.arrived(late, answer("main", Ok(observation("main")))));
    assert!(state.answer.is_none() && state.loading.is_some());
}
