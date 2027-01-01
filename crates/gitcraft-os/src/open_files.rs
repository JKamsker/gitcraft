//! How many files the app may have open at once.

/// What macOS allows at most unless told otherwise (`OPEN_MAX`). It refuses a soft limit
/// above it, even where the hard one is unlimited.
const MOST: libc::rlim_t = 10_240;

/// Raises this process's soft limit of open files as far as it may. macOS starts apps with 256,
/// and the folder watches of all tabs together get a twelfth of it: enough for a few tabs.
/// Programs started later inherit it, as they do a shell's `ulimit -n`.
pub fn allow_many_open_files() -> std::io::Result<()> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a structure of ours, for this process.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let wanted = limit.rlim_max.min(MOST);
    if limit.rlim_cur >= wanted {
        return Ok(());
    }
    limit.rlim_cur = wanted;
    // SAFETY: as above; the hard limit stays as it is.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_limit_is_raised_and_never_lowered() -> std::io::Result<()> {
        let now = || {
            let mut limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: a structure of ours, for this process.
            let read = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
            assert_eq!(read, 0);
            (limit.rlim_cur, limit.rlim_max)
        };
        let (soft, hard) = now();
        for _ in 0..2 {
            super::allow_many_open_files()?;
            assert_eq!(now(), (soft.max(hard.min(super::MOST)), hard));
        }
        Ok(())
    }
}
