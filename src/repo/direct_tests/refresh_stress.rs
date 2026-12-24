//! Refreshing far faster than a repository can be read (#195): neither jobs nor processes pile up.

use super::*;
use crate::repo::RepoTab;
use std::time::{Duration, Instant};

/// Refreshes, over all the tabs.
const REFRESHES: usize = 200;

/// The most jobs one tab may have on their way: the reload under way and the reads that go with
/// it, or that its answer starts. Far fewer than the refreshes asked for.
const OUTSTANDING: u64 = 24;

#[test]
fn two_hundred_rapid_refreshes_pile_up_neither_jobs_nor_processes() -> Result<(), String> {
    let dir = repo("refresh-stress");
    let ctx = egui::Context::default();
    let mut tabs: Vec<RepoTab> = (0..2)
        .map(|_| {
            let mut tab = RepoTab::new_deferred(dir.clone(), &ctx);
            tab.life.shown(Instant::now());
            tab
        })
        .collect();
    let mut most = 0;
    for i in 0..REFRESHES {
        let tab = &mut tabs[i % 2];
        match i % 3 {
            0 => tab.refresh(&ctx),
            1 => tab.refresh_on_focus(&ctx),
            _ => tab.reload(&ctx),
        }
        tab.poll(&ctx);
        most = most.max(tab.tx.answers.outstanding());
        // Whatever else this test process runs shares these: they are bounded for all of it.
        if let Some(now) = crate::processes::counts() {
            assert!(now.active <= crate::processes::MOST_ACTIVE, "{now:?}");
        }
    }
    let started: Vec<u64> = tabs.iter().map(|tab| tab.reads).collect();
    for tab in &mut tabs {
        let until = Instant::now() + Duration::from_secs(60);
        while tab.loading || tab.reload_again || tab.tx.answers.outstanding() > 0 {
            if Instant::now() > until {
                return Err(format!("{} jobs left", tab.tx.answers.outstanding()));
            }
            tab.poll(&ctx);
            most = most.max(tab.tx.answers.outstanding());
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(tab.load_error.is_none());
        assert_eq!(tab.history.len(), 1);
    }
    for tab in tabs {
        tab.close_and_wait(Duration::from_secs(30))?;
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(most <= OUTSTANDING, "{most} jobs of one tab at once");
    assert!(
        started.iter().sum::<u64>() < REFRESHES as u64,
        "each refresh started a read of its own: {started:?}"
    );
    Ok(())
}
