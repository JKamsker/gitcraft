//! Setting up the watching of a tab again before it is done (#195).

use super::{Msg, RepoTab, start_watcher};
use crate::repo::messages::record_jobs;
use crate::tasks::with_cancellation;

/// Watched again (the configuration changed, say) before the first setup is done: that one is
/// cancelled, so that it never walks the tree, or drops the watcher it made. So does the end of
/// the tab.
#[test]
fn a_newer_setup_of_the_watching_cancels_the_one_before() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.path().to_path_buf(), &ctx);
    let (first, old) = tab.next_watch(&tab.tx.cancel.clone());
    assert!(!old.is_cancelled());
    let (second, new) = tab.next_watch(&tab.tx.cancel.clone());
    assert!(old.is_cancelled() && !new.is_cancelled());
    assert!(first < second && tab.watches == second);
    let watcher = |cancel: &crate::tasks::Cancellation| {
        let (tx, _rx) = std::sync::mpsc::channel();
        with_cancellation(cancel.clone(), || {
            start_watcher(dir.path(), tx, ctx.clone())
        })
        .is_some()
    };
    assert_eq!((watcher(&old), watcher(&new)), (false, true));
    drop(tab);
    assert!(new.is_cancelled());
    Ok(())
}

/// The setup `watch` starts is the one that `watch` again cancels.
#[test]
fn watching_again_cancels_the_setup_under_way() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(dir.path().to_path_buf(), &ctx);
    let ((), setups) = record_jobs(|| {
        tab.watch(&ctx);
        tab.watch(&ctx);
    });
    let made: Vec<bool> = setups
        .into_iter()
        .map(|setup| matches!(setup(), Msg::Watcher(_, Some(_))))
        .collect();
    assert_eq!(made, [false, true]);
    Ok(())
}

/// Every Git command opens the config files that all tabs watch. The watcher isn't even told
/// of files opened and read, or of one closed after it was written (#327).
#[test]
fn files_only_read_make_no_events() -> Result<(), String> {
    use notify::Watcher;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = dir.path().join("config");
    std::fs::write(&file, "[user]\n").map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    let handler = move |event: notify::Result<notify::Event>| drop(tx.send(event));
    let mut watcher = notify::RecommendedWatcher::new(handler, super::watch_config())
        .map_err(|e| e.to_string())?;
    watcher
        .watch(dir.path(), notify::RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;
    for _ in 0..50 {
        std::fs::read(&file).map_err(|e| e.to_string())?;
    }
    std::fs::write(&file, "[core]\n").map_err(|e| e.to_string())?;
    // The write's own event comes after those of the reads, if there are any.
    loop {
        let event = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|e| format!("the write was not told of: {e}"))?
            .map_err(|e| e.to_string())?;
        assert!(!event.kind.is_access(), "{event:?}");
        // On macOS the folder's own beginnings can come first.
        if event.kind.is_modify() {
            return Ok(());
        }
    }
}
