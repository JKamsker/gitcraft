//! Whether an owned process group has come down to its anchor. What this finds decides only
//! how long the caller waits: nothing here is signalled, and no number found is handed out.

#[cfg(any(target_os = "linux", test))]
use std::io;

/// Whether nothing but `anchor`, which leads the group and is alive, is in its group.
/// `false` when that can't be told, so that the caller waits as if something were.
#[cfg(target_os = "linux")]
pub(super) fn only_anchor(anchor: i32) -> bool {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    let listed = entries.filter_map(|entry| match entry {
        Ok(entry) => entry.file_name().to_str()?.parse().ok().map(Ok),
        Err(e) => Some(Err(e)),
    });
    alone(anchor, listed, |pid| {
        // SAFETY: a plain query by number, without pointers.
        let group = unsafe { libc::getpgid(pid) };
        if group >= 0 {
            return Ok(Some(group));
        }
        let error = io::Error::last_os_error();
        // Ended since it was listed.
        if error.raw_os_error() == Some(libc::ESRCH) {
            return Ok(None);
        }
        Err(error)
    })
}

/// [`only_anchor`] for the processes `listed`, whose group `group_of` tells (`None` for one
/// that is gone).
///
/// A job that is on its way out (a hook's `setsid` that hasn't run yet) still counts. One
/// that has left doesn't, nor does anything started by it: what is outside can't come in
/// unless it asks for this very group.
#[cfg(any(target_os = "linux", test))]
fn alone(
    anchor: i32,
    listed: impl Iterator<Item = io::Result<i32>>,
    group_of: impl Fn(i32) -> io::Result<Option<i32>>,
) -> bool {
    let mut anchor_seen = false;
    for pid in listed {
        let Ok((pid, group)) = pid.and_then(|pid| Ok((pid, group_of(pid)?))) else {
            return false;
        };
        if group == Some(anchor) {
            if pid != anchor {
                return false;
            }
            anchor_seen = true;
        }
    }
    // Not listed: this isn't the list of the processes we know.
    anchor_seen
}

/// The kernel lists the group itself here, in one call.
#[cfg(target_os = "macos")]
pub(super) fn only_anchor(anchor: i32) -> bool {
    // From <sys/proc_info.h>; `libc` has the function only.
    const PROC_PGRP_ONLY: u32 = 2;
    let Ok(group) = u32::try_from(anchor) else {
        return false;
    };
    // Room for a second one is enough to know that there is one.
    let mut members = [0i32; 4];
    let size = std::mem::size_of_val(&members) as libc::c_int;
    // SAFETY: the buffer is ours, and its size is given in bytes.
    let filled =
        unsafe { libc::proc_listpids(PROC_PGRP_ONLY, group, members.as_mut_ptr().cast(), size) };
    // In bytes too; 0 when it failed.
    let listed = usize::try_from(filled).unwrap_or(0) / std::mem::size_of::<i32>();
    members.get(..listed) == Some(&[anchor])
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn only_anchor(_anchor: i32) -> bool {
    false
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;

    /// The groups of a made-up list of processes: 50 leads the group asked about.
    fn group(pid: i32) -> io::Result<Option<i32>> {
        match pid {
            50 | 51 => Ok(Some(50)),
            60 => Ok(None),
            70 => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            other => Ok(Some(other)),
        }
    }

    #[test]
    fn only_a_full_list_with_the_anchor_alone_says_so() {
        for (listed, expected) in [
            (&[1, 2, 50, 60, 80][..], true),
            (&[1, 50, 51], false),
            (&[51, 50], false),
            (&[1, 2, 80], false),
            (&[1, 50, 70], false),
            (&[], false),
        ] {
            let listed = listed.iter().copied();
            assert_eq!(alone(50, listed.clone().map(Ok), group), expected);
            let cut_off = listed
                .map(Ok)
                .chain([Err(io::Error::from(io::ErrorKind::Other))]);
            assert!(!alone(50, cut_off, group));
        }
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod owned_tests {
    use crate::OwnedChild;
    use std::io::{self, Read};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// Runs `script` to its end, and returns whether it left nothing then, and its owner.
    fn run(script: &str) -> io::Result<(bool, OwnedChild)> {
        let mut command = Command::new("sh");
        command
            .args(["-c", script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = OwnedChild::spawn(command)?;
        assert!(!child.left_nothing(), "still running");
        if let Some(mut out) = child.stdout() {
            out.read_to_end(&mut Vec::new())?;
        }
        let until = Instant::now() + Duration::from_secs(10);
        while child.observe()?.is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok((child.left_nothing(), child))
    }

    #[test]
    fn a_command_that_started_nothing_or_waited_for_it_left_nothing() -> io::Result<()> {
        for script in ["sleep 0.02", "sleep 0.02 & wait"] {
            let (nothing, mut child) = run(script)?;
            assert!(nothing, "{script}");
            child.finish()?;
        }
        Ok(())
    }

    #[test]
    fn a_job_still_in_the_group_is_seen_until_it_ends() -> io::Result<()> {
        let (nothing, mut child) = run("sleep 0.3 >/dev/null & sleep 0.02")?;
        assert!(!nothing);
        let until = Instant::now() + Duration::from_secs(10);
        while !child.left_nothing() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Whether whoever adopts it has collected it is up to the machine, so only its end is.
        child.finish()?;
        Ok(())
    }
}
