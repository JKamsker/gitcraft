//! The drain window of an ended child, on an I/O loop held up by other work.
use super::*;

/// The I/O loop starts and reaps every child itself, which can hold it up for longer than an
/// ended child's drain window. Its output is then late because nobody read it, not because
/// something kept it open (#211: a Windows LFS push failed that way).
#[test]
fn a_held_up_loop_is_not_mistaken_for_output_kept_open() -> Result<(), String> {
    let service = Service::new(2, 4).map_err(|e| e.to_string())?;
    let window = Duration::from_millis(100);
    let busy = service.submit(
        command("hang")?,
        Options {
            // Asked on the loop at every look at this child: each one outlasts the window.
            cancelled: Some(Box::new(move || {
                std::thread::sleep(window + window / 2);
                false
            })),
            ..Default::default()
        },
    )?;
    until(|| service.counts().spawned == 1)?;
    for _ in 0..6 {
        let out = service
            .submit(
                command("fail")?,
                Options {
                    drain_for: window,
                    ..Default::default()
                },
            )?
            .wait()?;
        assert_eq!(out.stopped, None);
        assert_eq!(out.status.code(), Some(7));
        assert!(String::from_utf8_lossy(&out.stderr).contains("child failed deliberately"));
    }
    busy.cancel();
    assert_eq!(busy.wait()?.stopped.as_deref(), Some("cancelled"));
    Ok(())
}
