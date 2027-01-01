//! How soon the end of a short command is noticed, and what becomes of the jobs it leaves.
use super::*;

const RUNS: usize = 21;

/// Most of what GitCraft runs is a Git command of a few milliseconds that only reads. Its
/// end used to be noticed at the next regular tick only, so nearly each of them took at least
/// [`POLL`].
///
/// The command outlasts the first tick, which comes as soon as it is started. The median
/// counts: on a busy machine some runs are slow, and before some were seen by a late first
/// tick.
#[test]
fn the_end_of_a_command_that_leaves_nothing_does_not_wait_for_a_tick() -> Result<(), String> {
    ends_before_a_tick(true)
}

/// A command that may leave something (any that writes) is checked for it, and didn't.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_end_of_a_command_that_left_nothing_does_not_wait_for_a_tick() -> Result<(), String> {
    ends_before_a_tick(false)
}

fn ends_before_a_tick(leaves_nothing: bool) -> Result<(), String> {
    let service = Service::new(1, 1).map_err(|e| e.to_string())?;
    let mut took = Vec::new();
    for _ in 0..RUNS {
        let mut command = Command::new("sleep");
        command.arg("0.005");
        let options = Options {
            leaves_nothing,
            ..Default::default()
        };
        let output = service.submit(command, options)?.wait()?;
        assert!(output.status.success());
        took.push(output.phases.ran + output.phases.drained);
    }
    service.shutdown();
    took.sort();
    assert!(took[RUNS / 2] < POLL * 3 / 4, "{took:?}");
    Ok(())
}

/// A hook can start a job that closes our pipes and then leaves the process group with
/// `setsid`. Such a job has until the tick to do so; a job that stays in the group is stopped.
#[test]
fn what_a_command_leaves_behind_has_a_moment_to_leave_its_group() -> Result<(), String> {
    let service = Service::new(1, 1).map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("gitcraft-left-behind-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for n in 0..RUNS {
        // The command itself outlasts the first tick, as a commit does.
        let job = "(sleep 0.01; : > soon-$N; sleep 1; : > late-$N) >/dev/null 2>&1 & sleep 0.005";
        let mut command = Command::new("sh");
        command
            .args(["-c", job])
            .current_dir(&dir)
            .env("N", n.to_string());
        let output = service.submit(command, Options::default())?.wait()?;
        assert!(output.status.success());
    }
    std::thread::sleep(Duration::from_millis(1500));
    let count = |what: &str| {
        (0..RUNS)
            .filter(|n| dir.join(format!("{what}-{n}")).exists())
            .count()
    };
    let (soon, late) = (count("soon"), count("late"));
    service.shutdown();
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    // As above, a busy machine can be too slow for some of them.
    assert!(
        soon > RUNS / 2,
        "only {soon} of {RUNS} jobs got their moment"
    );
    assert_eq!(late, 0, "jobs in the group are stopped");
    Ok(())
}
