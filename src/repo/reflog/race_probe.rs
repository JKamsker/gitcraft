// TEMPORARY DIAGNOSTIC PROBE (issue #211), never merged: removes a repository while the
// tab dropped just before still has its jobs (reads, the lost-commit scan, the watcher)
// running, as the reflog/test-lane/stack fixtures did when they hung on Windows.

fn probe_once(worker: usize, round: usize, drain: bool) -> Result<(Duration, Option<String>, usize), String> {
    let repo = Repo::new(&format!("probe-{worker}-{round}"))?;
    repo.commit("base.txt")?;
    repo.commit("second.txt")?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_owned(), &ctx);
    // Vary the phase the tab is in when it is dropped.
    let polls = (worker * 7 + round * 3) % 12;
    for _ in 0..polls {
        tab.poll(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    if round % 2 == 0 {
        tab.apply(Action::Reflog(ReflogAct::FindLost), &ctx);
    }
    let drained = if drain {
        tab.close_and_wait(Duration::from_secs(10)).err()
    } else {
        drop(tab);
        None
    };
    let started = Instant::now();
    let first = std::fs::remove_dir_all(repo.path())
        .err()
        .map(|e| e.to_string())
        .or(drained);
    let took = started.elapsed();
    // What is left (a failed removal), counted before the fixture's own drop retries.
    let left = walk_count(repo.path());
    Ok((took, first, left))
}

fn walk_count(path: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| {
            1 + if e.path().is_dir() {
                walk_count(&e.path())
            } else {
                0
            }
        })
        .sum()
}

#[test]
fn race_probe_remove_while_dropped_tab_jobs_run() -> Result<(), String> {
    race_probe(false)
}

#[test]
fn race_probe_remove_after_draining_the_tab() -> Result<(), String> {
    race_probe(true)
}

fn race_probe(drain: bool) -> Result<(), String> {
    const WORKERS: usize = 4;
    const ROUNDS: usize = 30;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    for worker in 0..WORKERS {
        let tx = tx.clone();
        std::thread::Builder::new()
            .name(format!("probe-{worker}"))
            .spawn(move || {
                for round in 0..ROUNDS {
                    let line = match probe_once(worker, round, drain) {
                        Ok((took, err, left)) => format!(
                            "[race-probe] worker={worker} round={round} remove_ms={} error={:?} left={left}",
                            took.as_millis(),
                            err
                        ),
                        Err(e) => format!("[race-probe] worker={worker} round={round} setup-error={e}"),
                    };
                    let _ = tx.send(line);
                }
                let _ = tx.send(format!("[race-probe] worker={worker} done"));
            })
            .map_err(|e| e.to_string())?;
    }
    drop(tx);
    let mut done = 0;
    let mut slowest = Duration::ZERO;
    let mut failures = 0;
    let started = Instant::now();
    let mut last = Instant::now();
    while done < WORKERS {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(line) => {
                eprintln!("{line}");
                if line.ends_with(" done") {
                    done += 1;
                }
                if line.contains("error=Some") || line.contains("setup-error") {
                    failures += 1;
                }
                slowest = slowest.max(last.elapsed());
                last = Instant::now();
            }
            Err(e) => {
                eprintln!(
                    "[hang-deadline race_probe] no probe progress for 60s ({e}) after {:?}",
                    started.elapsed()
                );
                std::thread::sleep(Duration::from_secs(15));
                return Err("a probe removal stopped making progress".into());
            }
        }
    }
    eprintln!("[race-probe] summary failures={failures} slowest_gap={slowest:?}");
    if failures > 0 {
        return Err(format!("{failures} removals failed"));
    }
    Ok(())
}
