//! The poller of a repository on another machine, with looks a test holds back: one at a time,
//! cancelled with the poller, and never taken for a later poller's (#195).

use std::sync::mpsc::{Receiver, channel};

use super::*;
use crate::repo::RepoTab;
use crate::tasks::cancellation;

const SOON: Duration = Duration::from_secs(20);

fn look(git: &str) -> Look {
    Look {
        git: git.to_owned(),
        ..Look::default()
    }
}

/// What a held look says: that it started, then (once let go) whether it was cancelled.
struct Held {
    started: Receiver<()>,
    let_go: Sender<Look>,
    cancelled: Receiver<bool>,
}

/// A poller for `tab`'s watching numbered `watch`, whose looks wait to be let go.
fn poller(tab: &RepoTab, watch: u64) -> Result<(Poller, Receiver<FsChange>, Held), String> {
    let target = remote::parse(&tab.path).ok_or("not remote")?;
    let (tx, changes) = channel();
    let (start, started) = channel();
    let (let_go, gate) = channel::<Look>();
    let (say, cancelled) = channel();
    let (gate, say, start) = (Mutex::new(gate), Mutex::new(say), Mutex::new(start));
    let mut poller = Poller::new(target, tx, tab.tx.clone(), watch);
    poller.look = Arc::new(move |_| {
        let lock = std::sync::PoisonError::into_inner;
        let _ = start.lock().unwrap_or_else(lock).send(());
        let look = gate.lock().ok()?.recv_timeout(SOON).ok();
        let _ = say.lock().ok()?.send(cancellation().is_cancelled());
        look
    });
    let held = Held {
        started,
        let_go,
        cancelled,
    };
    Ok((poller, changes, held))
}

/// Ticks `poller` as if its next look were due.
fn due(poller: &mut Poller, ctx: &egui::Context) {
    poller.next = Instant::now();
    poller.tick(ctx);
}

fn ended(poller: &Poller) -> Result<(), String> {
    let until = Instant::now() + SOON;
    while poller.running.load(Ordering::Acquire) {
        if Instant::now() > until {
            return Err("the look never ended".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[test]
fn one_slow_look_at_a_time_and_each_change_is_told_once() -> Result<(), String> {
    let ctx = egui::Context::default();
    let tab = RepoTab::new_deferred("ssh://nowhere.invalid/r".into(), &ctx);
    let (mut poller, changes, held) = poller(&tab, 1)?;
    due(&mut poller, &ctx);
    held.started.recv_timeout(SOON).map_err(text)?;
    for _ in 0..20 {
        due(&mut poller, &ctx);
    }
    held.let_go.send(look("a")).map_err(text)?;
    ended(&poller)?;
    assert!(held.started.try_recv().is_err(), "no look queued behind it");
    // The first look is what the later ones are compared with.
    assert!(matches!(tab.rx.try_recv(), Ok(Msg::Watcher(1, None))));
    for (now, told) in [("a", None), ("b", Some(FsChange::Git)), ("b", None)] {
        due(&mut poller, &ctx);
        held.started.recv_timeout(SOON).map_err(text)?;
        held.let_go.send(look(now)).map_err(text)?;
        ended(&poller)?;
        assert_eq!(changes.try_recv().ok(), told, "{now}");
    }
    assert!(tab.rx.try_recv().is_err(), "it arrives once");
    Ok(())
}

/// Parking a view, suspending it or watching it anew drops the poller: its look is cancelled,
/// and one that answers all the same is not the new poller's.
#[test]
fn a_look_outliving_its_poller_is_cancelled_and_dropped() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("ssh://nowhere.invalid/r".into(), &ctx);
    tab.life.shown(Instant::now());
    let (old, _) = tab.next_watch(&tab.tx.cancel.clone());
    let (mut poller, changes, held) = poller(&tab, old)?;
    due(&mut poller, &ctx);
    held.started.recv_timeout(SOON).map_err(text)?;
    let running = Arc::clone(&poller.running);
    drop((poller, changes));
    let (new, _) = tab.next_watch(&tab.tx.cancel.clone());
    held.let_go.send(look("late")).map_err(text)?;
    assert!(held.cancelled.recv_timeout(SOON).map_err(text)?);
    let arrived = tab.rx.recv_timeout(SOON).map_err(text)?;
    tab.shown = true;
    tab.loading = true;
    tab.recheck_after_load = false;
    assert!(matches!(arrived, Msg::Watcher(n, None) if n == old));
    tab.handle(arrived, &ctx);
    assert!(!tab.recheck_after_load, "a stale look says nothing arrived");
    tab.handle(Msg::Watcher(new, None), &ctx);
    assert!(tab.recheck_after_load, "the new one's does");
    let until = Instant::now() + SOON;
    while running.load(Ordering::Acquire) {
        assert!(Instant::now() < until, "the slot is let go of");
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

/// A look still queued when its poller goes never runs, and lets its slot go.
#[test]
fn a_look_cancelled_in_the_queue_never_runs() -> Result<(), String> {
    let ctx = egui::Context::default();
    let tab = RepoTab::new_deferred("ssh://nowhere.invalid/r".into(), &ctx);
    let (mut poller, _changes, held) = poller(&tab, 1)?;
    poller.scope.0.cancel();
    due(&mut poller, &ctx);
    ended(&poller)?;
    assert!(held.started.try_recv().is_err());
    assert!(tab.rx.try_recv().is_err());
    Ok(())
}
