//! Waiting for what a test started in the tab: on that work itself, never on a clock.

use std::time::Duration;

use super::statuses;
use crate::repo::RepoTab;
use crate::repo::timeline::Awaiting;

/// Polls the tab until `done` holds. No clock decides when to stop: however slow the machine,
/// it waits while the tab still has work under way (CI's watchdog bounds a real hang). Once
/// nothing is under way and `done` still fails, it never will: the test fails here, saying
/// what the tab holds.
pub(super) fn wait(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    what: &str,
    done: impl Fn(&RepoTab) -> bool,
) {
    loop {
        tab.poll(ctx);
        if done(tab) {
            return;
        }
        assert!(
            under_way(tab),
            "{what}: nothing is under way; {}",
            state(tab)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits until the steps of the release started have stopped (all done, or one failed) and
/// what they did is read and on the timeline.
pub(super) fn wait_stopped(tab: &mut RepoTab, ctx: &egui::Context) {
    wait(tab, ctx, "the release's steps", |t| {
        idle(t)
            && t.release
                .as_ref()
                .and_then(|r| r.run.as_ref())
                .is_some_and(|r| !r.running())
    });
}

/// Waits until the operation started (an undo, a redo) is done, read and on the timeline.
pub(super) fn wait_idle(tab: &mut RepoTab, ctx: &egui::Context) {
    wait(tab, ctx, "the operation", idle);
}

/// Read, nothing running, the timeline in and not waiting for a read.
pub(super) fn idle(tab: &RepoTab) -> bool {
    tab.settled()
        && tab.history_gen > 0
        && tab.timeline.loaded
        && tab.timeline.awaiting == Awaiting::Nothing
}

/// Something these tests wait for is still to come: a read (the first one included), an
/// operation (a release's steps hold it from their start until they stop), the timeline kept
/// on disk, or a release's draft.
fn under_way(tab: &RepoTab) -> bool {
    !tab.settled()
        || tab.opening()
        || !tab.timeline.loaded
        || tab.release.as_ref().is_some_and(|r| r.draft.is_none())
}

fn state(tab: &RepoTab) -> String {
    format!(
        "busy_op={:?} loading={} history_gen={} timeline_loaded={} awaiting={:?} \
         release={} draft={} steps={:?} status={:?}",
        tab.busy_op,
        tab.loading,
        tab.history_gen,
        tab.timeline.loaded,
        tab.timeline.awaiting,
        tab.release.is_some(),
        tab.release.as_ref().is_some_and(|r| r.draft.is_some()),
        statuses(tab),
        tab.status.as_deref(),
    )
}
