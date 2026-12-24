//! The drain window of an ended child, on an I/O loop held up by other work.
use super::*;
use std::sync::atomic::AtomicBool;

/// The I/O loop starts and reaps every child itself, which can hold it up for longer than an
/// ended child's drain window. The end of its output is then seen late because nobody
/// looked, not because something kept it open (#211: a Windows LFS push failed with that
/// message, perhaps for this reason).
#[test]
fn a_held_up_loop_is_not_mistaken_for_output_kept_open() -> Result<(), String> {
    let service = Service::new(7, 7).map_err(|e| e.to_string())?;
    let window = Duration::from_secs(2);
    let hold_up = Arc::new(AtomicBool::new(false));
    let held = Arc::clone(&hold_up);
    let busy = service.submit(
        command("hang")?,
        Options {
            // Asked on the loop at every look at this child: once, it outlasts the window.
            cancelled: Some(Box::new(move || {
                if held.swap(false, Ordering::Relaxed) {
                    std::thread::sleep(window + window / 5);
                }
                false
            })),
            ..Default::default()
        },
    )?;
    until(|| service.counts().spawned == 1)?;
    let effects: Vec<_> = (0..6)
        .map(|n| std::env::temp_dir().join(format!("gitcraft-held-up-{}-{n}", std::process::id())))
        .collect();
    let mut tasks = Vec::new();
    for effect in &effects {
        // Ends once a child of its own has its output, which lets go of it a second later.
        let mut command = command("descendant")?;
        command.env("GITCRAFT_PROCESS_TEST_EFFECT", effect);
        let options = Options {
            drain_for: window,
            ..Default::default()
        };
        tasks.push(service.submit(command, options)?);
    }
    let all_ready = || effects.iter().all(|e| e.with_extension("ready").exists());
    // Twelve programs started: twice the usual time.
    until(all_ready).or_else(|_| until(all_ready))?;
    // The loop sees them end, and is held up when their output closes.
    std::thread::sleep(Duration::from_millis(200));
    hold_up.store(true, Ordering::Relaxed);
    let ended: Result<Vec<_>, String> = tasks.into_iter().map(|task| task.wait()).collect();
    for effect in &effects {
        let _ = std::fs::remove_file(effect);
        let _ = std::fs::remove_file(effect.with_extension("ready"));
    }
    for out in ended? {
        assert_eq!(out.stopped, None);
        assert!(out.status.success());
    }
    busy.cancel();
    assert_eq!(busy.wait()?.stopped.as_deref(), Some("cancelled"));
    Ok(())
}
