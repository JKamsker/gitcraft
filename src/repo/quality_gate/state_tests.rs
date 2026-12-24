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
    let number = state.start(
        wanted(name),
        Cancellation::default(),
        Cancellation::default(),
    );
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
    // A server that only failed first doesn't hide it.
    let mut state = State::default();
    arrive(&mut state, "main", Err(Failure::Unreachable));
    state.restore(saved(1));
    assert!(state.known(&query("main"), "c").is_some());
}

#[test]
fn a_read_the_checkout_moved_on_from_is_stopped_and_its_answer_dropped() {
    let mut state = State::default();
    let cancel = Cancellation::default();
    let number = state.start(wanted("main"), cancel.clone(), Cancellation::default());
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
    let number = state.start(wanted("main"), cancel.clone(), Cancellation::default());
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
    let number = state.start(wanted("main"), cancel.clone(), Cancellation::default());
    state.cancel(wanted("main"));
    assert!(cancel.is_cancelled() && !state.reading());
    let now = Instant::now();
    assert!(state.held(&wanted("main"), now).is_some());
    assert!(state.held(&wanted("feature"), now).is_none());
    assert!(state.held(&wanted("main"), now + REFRESH).is_none());
    state.arrived(number, answer("main", Err(Failure::Cancelled)));
    let kept = state.current(&query("main"), "c");
    assert!(kept.is_some_and(|a| a.result.is_ok()));
    state.start(
        wanted("main"),
        Cancellation::default(),
        Cancellation::default(),
    );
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
fn a_changed_binding_forgets_everything_but_the_read_winding_down() {
    let mut state = State::default();
    good(&mut state, "main");
    let cancel = Cancellation::default();
    let late = state.start(wanted("main"), cancel.clone(), Cancellation::default());
    state.reset();
    assert!(cancel.is_cancelled());
    assert!(state.known(&query("main"), "c").is_none());
    assert!(
        !state.slot(Some(&wanted("main"))),
        "never two reads at once"
    );
    assert!(!state.arrived(late, answer("main", Ok(observation("main")))));
    assert!(state.answer.is_none() && state.slot(Some(&wanted("main"))));
    let next = state.start(
        wanted("main"),
        Cancellation::default(),
        Cancellation::default(),
    );
    assert_ne!(late, next);
}

#[test]
fn a_failing_server_confirms_no_other_branch_either() {
    let shown = |state: &State| state.current(&query("main"), "c").is_some();
    let known = |state: &State| state.known(&query("main"), "c").is_some();
    let mut state = State::default();
    good(&mut state, "main");
    arrive(&mut state, "feature", Err(Failure::Unreachable));
    assert!(!shown(&state) && known(&state));
    // A rate limit met while reading findings, also of a read that was stopped.
    let limited = Answer {
        report: Some(Err(Failure::RateLimited(Some(600)))),
        ..answer("feature", Ok(observation("feature")))
    };
    good(&mut state, "main");
    let cancel = Cancellation::default();
    let number = state.start(wanted("feature"), cancel.clone(), Cancellation::default());
    cancel.cancel();
    assert!(
        state.arrived(number, limited),
        "marks on a diff must go too"
    );
    assert!(!shown(&state) && known(&state), "nor the latest answer");
    let now = Instant::now();
    let limited = |state: &State, at| matches!(state.waiting(at), Some(Failure::RateLimited(_)));
    assert!(limited(&state, now) && !limited(&state, now + Duration::from_secs(3_601)));
    good(&mut state, "other");
    assert!(!shown(&state) && known(&state) && !limited(&state, now));
    good(&mut state, "main");
    // Refused access is to the whole project, whichever part of the read met it.
    let forbidden = Answer {
        report: Some(Err(Failure::Forbidden)),
        ..answer("feature", Ok(observation("feature")))
    };
    let number = state.start(
        wanted("feature"),
        Cancellation::default(),
        Cancellation::default(),
    );
    state.arrived(number, forbidden.clone());
    assert!(!known(&state));
    // Also when that read was stopped.
    good(&mut state, "main");
    let cancel = Cancellation::default();
    let number = state.start(wanted("feature"), cancel.clone(), Cancellation::default());
    cancel.cancel();
    assert!(state.arrived(number, forbidden));
    assert!(!shown(&state) && !known(&state));
    good(&mut state, "main");
    arrive(&mut state, "feature", Err(Failure::Unauthorized));
    assert!(!shown(&state) && !known(&state));
}

#[test]
fn a_branch_without_an_analysis_any_more_has_no_last_result() {
    let mut state = State::default();
    good(&mut state, "main");
    let gone = Observation {
        analysis: None,
        ..observation("main")
    };
    arrive(&mut state, "main", Ok(gone));
    assert!(state.known(&query("main"), "c").is_none());
}

#[test]
fn a_lost_read_is_a_timeout_and_a_suspended_tabs_frees_its_slot_at_once() {
    let mut state = State::default();
    let cancel = Cancellation::default();
    state.start(wanted("main"), cancel.clone(), Cancellation::default());
    if let Some(loading) = &mut state.loading
        && let Some(long_ago) = loading.started.checked_sub(LOST_AFTER)
    {
        loading.started = long_ago;
        assert!(state.give_up_lost() && cancel.is_cancelled());
        assert!(state.slot(Some(&wanted("main"))));
        let shown = state.current(&query("main"), "c").map(|a| a.result.clone());
        assert_eq!(shown, Some(Err(Failure::Timeout)));
        assert!(state.schedule.not_before.is_some(), "backed off from");
    }
    let mut state = State::default();
    let tab = Cancellation::default();
    state.start(wanted("main"), tab.child(), tab.clone());
    tab.cancel();
    assert!(!state.give_up_lost());
    assert!(state.slot(Some(&wanted("main"))));
    assert!(state.schedule.not_before.is_none() && state.answer.is_none());
}

#[test]
fn a_rate_limit_drops_a_refresh_asked_for_before_it_and_outlasts_other_failures() {
    let limit = || Err(Failure::RateLimited(Some(3_600)));
    let mut state = State::default();
    let number = state.start(
        wanted("main"),
        Cancellation::default(),
        Cancellation::default(),
    );
    state.cancel(wanted("main"));
    state.ask(true);
    let now = Instant::now();
    assert!(state.reading() && state.held(&wanted("main"), now).is_none());
    state.arrived(number, answer("main", limit()));
    assert!(!state.asked, "asked before the server said to wait");
    let until = state.schedule.not_before;
    arrive(&mut state, "main", Err(Failure::Timeout));
    assert_eq!(state.schedule.not_before, until);
    assert_eq!(
        state.waiting(now),
        Some(&Failure::RateLimited(Some(3_600))),
        "not the refresh's timeout"
    );
}

#[test]
fn what_the_connection_before_answers_is_not_about_the_one_used_now() {
    let mut state = State::default();
    state.follow(Some((&query("main"), "c")));
    let number = state.start(
        wanted("main"),
        Cancellation::default(),
        Cancellation::default(),
    );
    state.reset();
    state.follow(Some((&query("main"), "another")));
    let limit = Failure::RateLimited(Some(600));
    assert!(!state.arrived(number, answer("main", Err(limit))));
    assert!(state.schedule.not_before.is_none() && state.loading.is_none());
}

#[test]
fn a_token_refused_while_reading_findings_leaves_no_last_result() {
    let mut state = State::default();
    good(&mut state, "main");
    let number = state.start(
        wanted("main"),
        Cancellation::default(),
        Cancellation::default(),
    );
    let refused = Answer {
        report: Some(Err(Failure::Unauthorized)),
        ..answer("main", Ok(observation("main")))
    };
    state.arrived(number, refused);
    assert!(state.known(&query("main"), "c").is_none());
}

#[test]
fn a_server_without_pull_requests_holds_off_no_plain_branch() {
    let mut state = State::default();
    let now = Instant::now();
    for (failure, waits) in [
        (Failure::PullRequestsUnsupported, false),
        (Failure::Timeout, true),
    ] {
        state.follow(Some((&query("feature"), "c")));
        arrive(&mut state, "feature", Err(failure));
        assert!(state.waiting(now).is_some());
        state.follow(Some((&query("main"), "c")));
        assert_eq!(state.waiting(now).is_some(), waits);
    }
}
