use std::time::{Duration, Instant};

use crate::repo::PendingOp;
use crate::repo::{OpKind, Refresh, RepoTab};

fn tab() -> RepoTab {
    let mut tab = RepoTab::new_deferred(
        std::env::temp_dir().join("gitcraft-lifecycle"),
        &Default::default(),
    );
    tab.last_op = Some(PendingOp {
        label: "Push".into(),
        ops: Vec::new(),
        refresh: Refresh::All,
        kind: OpKind::plain(),
        quiet: false,
    });
    tab
}

/// An operation takes the slot and the clock together and gives both back; the one before
/// can still be run again unless it is begun anew.
#[test]
fn an_operation_takes_the_slot_and_its_clock_and_gives_both_back() {
    let mut tab = tab();
    let before = Instant::now();
    tab.begin_op("Fold");
    assert_eq!(tab.busy_op.as_deref(), Some("Fold"));
    assert!(tab.last_op.is_some(), "still to run again after signing in");
    assert!(tab.end_op().is_some_and(|started| started >= before));
    assert!(tab.busy_op.is_none() && tab.op_started.is_none());

    tab.begin_op_anew("Restack");
    assert!(tab.busy_op.is_some() && tab.op_started.is_some());
    assert!(
        tab.last_op.is_none(),
        "an earlier operation is not run again"
    );
}

/// A step that isn't timed leaves the clock alone, both ways.
#[test]
fn an_untimed_step_leaves_the_clock_alone() {
    let mut tab = tab();
    tab.hold_busy("Checking");
    assert!(tab.busy_op.is_some() && tab.op_started.is_none());
    let Some(started) = Instant::now().checked_sub(Duration::from_secs(1)) else {
        return;
    };
    tab.begin_op_at("Stage", started);
    tab.let_go_busy();
    assert!(tab.busy_op.is_none());
    assert_eq!(tab.op_started, Some(started));
}
