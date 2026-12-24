//! One analyzer run, as a process gitcraft owns.

use std::path::Path;
use std::time::{Duration, Instant};

use super::config::Runnable;
use super::request::Prepared;
use super::response::{read, shown};
use super::{Failure, Report};
use crate::git;
use crate::tasks::{self, Cancellation};

/// An analyzer that writes more is stopped.
const MAX_OUTPUT: usize = 8 << 20;
/// So much of the end of its error output is shown.
const SAID: usize = 2000;

/// What git (which starts the shell) sets for its aliases and would lead git commands of the
/// analyzer astray, or gives away nothing it needs.
const UNSET: &str = "unset GIT_DIR GIT_WORK_TREE GIT_PREFIX GIT_INDEX_FILE \
                     GIT_CONFIG_PARAMETERS GIT_OPTIONAL_LOCKS GITCRAFT_SCRIPT";

/// Runs `analyzer` at the top of the repository `repo`, on its machine, with `request` on its
/// input, until it ends, its timeout passes or `cancel` is cancelled: then it is stopped, with
/// what it started. Nothing runs unless the file it is of is still the one trusted. Waits, so
/// not on the window's thread.
pub(crate) fn run(
    repo: &Path,
    analyzer: &Runnable,
    request: &Prepared,
    cancel: &Cancellation,
) -> Result<Report, Failure> {
    let asked = tasks::with_cancellation(cancel.clone(), || {
        Ok(analyzer.current(repo)?.then(|| request.json(repo)))
    });
    let asked = match asked {
        _ if cancel.is_cancelled() => return Err(Failure::Cancelled),
        Ok(Some(asked)) => asked,
        Ok(None) => return Err(Failure::Changed),
        Err(why) => return Err(not_run(why)),
    };
    let analyzer = analyzer.analyzer();
    let timeout = Duration::from_secs(analyzer.timeout);
    let script = format!("{UNSET}\n{}", analyzer.command);
    let began = Instant::now();
    let ran = tasks::with_cancellation(cancel.clone(), || {
        git::run_shell_with(repo, &script, asked, timeout, MAX_OUTPUT)
    });
    if cancel.is_cancelled() {
        return Err(Failure::Cancelled);
    }
    let ran = match ran {
        Ok(ran) => ran,
        // On another machine a wait for the connection comes first, and `why` tells the two
        // apart.
        Err(_) if began.elapsed() >= timeout && !crate::remote::is_remote(repo) => {
            return Err(Failure::TimedOut(analyzer.timeout));
        }
        Err(why) => return Err(not_run(why)),
    };
    if ran.code != 0 {
        let code = (ran.code >= 0).then_some(ran.code);
        return Err(Failure::Exited(code, tail(&ran.stderr)));
    }
    // Each of the two is ended at the limit; here they count together.
    if ran.stdout.len() + ran.stderr.len() > MAX_OUTPUT {
        return Err(Failure::NotRun(format!("> {} MiB", MAX_OUTPUT >> 20)));
    }
    read(&ran.stdout, &request.revisions)
}

fn not_run(why: String) -> Failure {
    Failure::NotRun(shown(&why, SAID))
}

/// The end of what it said on its error output.
fn tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let text = text.trim();
    let from = text
        .char_indices()
        .rev()
        .nth(SAID - 1)
        .map_or(0, |(i, _)| i);
    shown(&text[from..], SAID)
}
