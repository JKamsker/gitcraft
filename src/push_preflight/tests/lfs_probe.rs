// TEMPORARY DIAGNOSTIC PROBE (issue #211), never merged: the LFS repair and reviewed push
// of `repaired_lfs_objects_are_uploaded_with_the_confirmed_push_even_without_a_hook`, four
// at a time, to see which step reports "kept its output open" under load.
fn lfs_probe_once() -> Result<(), String> {
    let f = Fixture::new().map_err(|e| format!("fixture: {e}"))?;
    std::fs::write(f.repo.join("asset.bin"), vec![b'x'; 6 * 1024 * 1024])
        .map_err(|e| format!("writing the asset: {e}"))?;
    f.git(&["add", "asset.bin"])
        .map_err(|e| format!("add: {e}"))?;
    f.git(&["commit", "-qm", "Asset"])
        .map_err(|e| format!("commit: {e}"))?;
    let plan = f
        .plan(f.profile())
        .map_err(|e| format!("scan before: {e}"))?;
    fix(&f.repo, &plan, "lfs").map_err(|e| format!("LFS repair: {e}"))?;
    let plan = f
        .plan(f.profile())
        .map_err(|e| format!("scan after: {e}"))?;
    execute(&f.repo, &plan, None).map_err(|e| format!("reviewed push: {e}"))?;
    Ok(())
}

#[test]
fn lfs_probe_four_at_a_time() -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    for worker in 0..4 {
        let tx = tx.clone();
        std::thread::Builder::new()
            .name(format!("lfs-probe-{worker}"))
            .spawn(move || {
                for round in 0..5 {
                    let started = std::time::Instant::now();
                    let result = lfs_probe_once();
                    let _ = tx.send(format!(
                        "[lfs-probe] worker={worker} round={round} took={:?} result={result:?}",
                        started.elapsed()
                    ));
                }
            })
            .map_err(|e| e.to_string())?;
    }
    drop(tx);
    let mut failures = 0;
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(line) => {
                eprintln!("{line}");
                if !line.ends_with("result=Ok(())") {
                    failures += 1;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => {
                eprintln!("[hang-deadline lfs_probe] no progress for 120s: {e}");
                std::thread::sleep(std::time::Duration::from_secs(15));
                return Err("stalled".into());
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} probe pushes failed"));
    }
    Ok(())
}
