use super::super::PAST;
use crate::repo::messages::{lose_jobs, record_jobs};
use crate::repo::running::Waiter;
use crate::repo::{Action, Dialog, Refresh, RepoTab, Undo, ops};

/// A merge whose check against the fence failed: the dialog asks about it, and Fetch, asked for
/// during the check, waits.
fn asking(ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred("/nonexistent/fence-waiters".into(), ctx);
    let lost = lose_jobs(&mut tab, ctx, |tab, ctx| {
        assert!(tab.fence_gate(merge("Merge side"), ctx).is_none());
        tab.apply(Action::Fetch, ctx);
        assert_eq!(tab.waiting, [Waiter::Fetch]);
    });
    assert_eq!(lost, 1);
    assert!(tab.fence_asking(), "{:?}", tab.status);
    assert!(tab.busy_op.is_none());
    tab
}

fn merge(label: &str) -> Action {
    Action::UndoableOps {
        label: label.to_owned(),
        ops: ops(&[&["merge", "refs/heads/side"]]),
        refresh: Refresh::All,
        undo: Undo::None,
    }
}

/// Another background task that ends while the dialog is open doesn't start what waits for the
/// operation it asks about.
#[test]
fn what_waits_stays_while_the_dialog_asks() {
    let ctx = egui::Context::default();
    let mut tab = asking(&ctx);
    let ((), jobs) = record_jobs(|| {
        tab.fence_dialog_answered(&ctx);
        tab.after_op(true, true, &ctx);
        tab.after_op(false, true, &ctx);
    });
    assert!(jobs.is_empty() && tab.busy_op.is_none());
    assert_eq!(tab.waiting, [Waiter::Fetch]);
}

#[test]
fn dismissing_the_dialog_drops_what_waited_and_says_so() {
    let ctx = egui::Context::default();
    let mut tab = asking(&ctx);
    tab.close_dialog();
    let ((), jobs) = record_jobs(|| tab.poll(&ctx));
    assert!(jobs.is_empty(), "nothing runs");
    assert!(tab.waiting.is_empty() && tab.busy_op.is_none());
    let status = tab.status.as_deref().cloned().unwrap_or_default();
    assert_eq!(
        status,
        ("Merge side (Fetch not run): cancelled".into(), false)
    );
    // With nothing waiting, a dismissal says nothing.
    let mut tab = asking(&ctx);
    tab.waiting.clear();
    tab.say_nothing();
    tab.close_dialog();
    tab.poll(&ctx);
    assert!(tab.status.is_none());
    // Something queued later isn't taken for the dialog's.
    tab.waiting.push_back(Waiter::Push);
    tab.poll(&ctx);
    assert_eq!(tab.waiting, [Waiter::Push]);
}

/// Confirmed, the operation runs and what waited goes on waiting for it.
#[test]
fn confirming_leaves_what_waited_to_the_operation() {
    let ctx = egui::Context::default();
    let mut tab = asking(&ctx);
    let Some(Dialog::Confirm { title, .. }) = tab.take_dialog() else {
        unreachable!("the dialog asks");
    };
    assert!(title.ends_with(PAST));
    let ((), jobs) = record_jobs(|| {
        tab.apply(merge(&title), &ctx);
        tab.poll(&ctx);
    });
    assert_eq!(jobs.len(), 1, "the merge");
    assert_eq!(tab.busy_op.as_deref(), Some(title.as_str()));
    assert_eq!(tab.waiting, [Waiter::Fetch]);
    // As `op_done` leaves it.
    tab.busy_op = None;
    let ((), jobs) = record_jobs(|| tab.after_op(true, false, &ctx));
    assert_eq!(jobs.len(), 1, "the fetch");
    assert_eq!(tab.busy_op.as_deref(), Some("Fetch"));
}

/// Confirmed while a background fetch holds the slot, the operation is refused: what waited for
/// it doesn't run once that fetch ends.
#[test]
fn a_confirmed_operation_refused_takes_what_waited_with_it() {
    let ctx = egui::Context::default();
    let mut tab = asking(&ctx);
    let Some(Dialog::Confirm { title, .. }) = tab.take_dialog() else {
        unreachable!("the dialog asks");
    };
    tab.busy_op = Some("Background fetch".into());
    let ((), jobs) = record_jobs(|| {
        tab.apply(merge(&title), &ctx);
        tab.poll(&ctx);
        tab.busy_op = None;
        tab.after_op(true, true, &ctx);
    });
    assert!(jobs.is_empty() && tab.waiting.is_empty());
    let (text, failed) = tab.status.as_deref().cloned().unwrap_or_default();
    assert!(failed && text.contains("Fetch not run"), "{text}");
}

/// A dialog opened while the fence was checked stays: the merge isn't asked about, and what
/// waited for it goes with it, as after one dismissed.
#[test]
fn a_dialog_opened_during_the_check_is_not_replaced() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/fence-late".into(), &ctx);
    lose_jobs(&mut tab, &ctx, |tab, ctx| {
        assert!(tab.fence_gate(merge("Merge side"), ctx).is_none());
        tab.apply(Action::Fetch, ctx);
        tab.show_dialog(Dialog::ContentRecovery);
    });
    assert!(matches!(*tab.dialog, Some(Dialog::ContentRecovery)));
    assert!(!tab.fence_asking() && tab.fence.asked.is_none());
    assert!(tab.busy_op.is_none() && tab.waiting.is_empty());
    let (text, failed) = tab.status.as_deref().cloned().unwrap_or_default();
    assert!(
        failed && text.contains("not started") && text.contains("Fetch not run"),
        "{text}"
    );
}
