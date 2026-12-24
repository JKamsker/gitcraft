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
