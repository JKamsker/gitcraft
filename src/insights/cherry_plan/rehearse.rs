//! Playing a choice of commits in a scratch worktree: each picked in turn onto the target, then
//! the test command on what they give. No branch, no checkout of the user's and no index of
//! theirs is touched.

use std::path::Path;

use crate::git::{self, RunStop, Scratch, Tested};
use crate::insights::transform::diff::{Listed, PLAIN, parse_numstat};

/// How scratch commits are made: no hook of the repository runs, nothing is signed (no key
/// prompt), and no resolution recorded earlier is put in unseen, nor one of these recorded.
/// Submodules aren't checked out there.
const SCRATCH_CONFIG: [&str; 8] = [
    "-c",
    "submodule.recurse=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "rerere.enabled=false",
];

/// Who scratch commits are made as when git knows nobody.
const FALLBACK_IDENTITY: [&str; 4] = [
    "-c",
    "user.name=gitcraft",
    "-c",
    "user.email=gitcraft@localhost",
];

/// What is played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rehearse {
    /// The commit picked onto (its full hash).
    pub target: String,
    /// The commits to pick, in order.
    pub picks: Vec<String>,
    /// Run on the result, when there is one.
    pub command: Option<String>,
}

/// How it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every commit was picked.
    Clean {
        /// What they give, and the files it changes on the target.
        tip: String,
        files: Vec<Listed>,
        /// Those that changed something, in order, and those that had nothing left to change.
        landed: Vec<String>,
        empty: Vec<String>,
    },
    /// Picking `commit` (the `step`th, from 1) stops on conflicts in these files.
    Stopped {
        step: usize,
        commit: String,
        files: Vec<String>,
        /// Those of them that are submodules. Without their commits Git can't see that one side
        /// is ahead of the other, so in the user's checkout they may well not conflict.
        submodules: Vec<String>,
    },
    /// Git refused `commit` for another reason.
    Failed {
        step: usize,
        commit: String,
        error: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rehearsal {
    pub played: Rehearse,
    pub outcome: Outcome,
    /// What the command said; `None` without a command or a result to run it on.
    pub tested: Option<Tested>,
    /// Why the scratch worktree is still there, when it is.
    pub left: Option<String>,
}

/// Plays `what` in a scratch worktree of `repo`, until done or `stop` stops it. For a
/// background thread. The worktree is removed in the end, however it ends.
pub fn rehearse(repo: &Path, what: &Rehearse, stop: &RunStop) -> Result<Rehearsal, String> {
    let scratch = Scratch::add_empty(repo, "rehearse", &what.target)?;
    scratch.checkout(&what.target)?;
    let outcome = play(repo, &scratch.path, what, stop)?;
    let command = what.command.as_deref().filter(|c| !c.trim().is_empty());
    let tested = command
        .filter(|_| matches!(outcome, Outcome::Clean { .. }) && !stop.stopped())
        .map(|command| test(&scratch.path, command, stop));
    // Its programs may hold the folder a moment longer.
    let left = scratch
        .remove_retrying(5, std::time::Duration::from_millis(200))
        .err();
    if stop.stopped() {
        return Err(match left {
            Some(why) => {
                let args = [("why", why.into())];
                let left = crate::i18n::message("cherry-plan-left", &args);
                format!("{} {left}", stopped())
            }
            None => stopped(),
        });
    }
    Ok(Rehearsal {
        played: what.clone(),
        outcome,
        tested,
        left,
    })
}

fn stopped() -> String {
    crate::i18n::text("cherry-plan-error-stopped").to_owned()
}

/// Newer Gits run hooks named in the configuration too, wherever `core.hooksPath` points:
/// what turns each of them off.
pub(super) fn configured_hooks_off(repo: &Path) -> Vec<String> {
    let ask = [
        "config",
        "--name-only",
        "-z",
        "--get-regexp",
        r"^hook\..*\.command$",
    ];
    // None is an error to it.
    let names = git::run(Some(repo), &ask).unwrap_or_default();
    let names: std::collections::BTreeSet<&str> = names
        .split('\0')
        .filter_map(|key| key.strip_suffix(".command"))
        .collect();
    names
        .iter()
        .map(|hook| format!("{hook}.enabled=false"))
        .collect()
}

fn play(repo: &Path, dir: &Path, what: &Rehearse, stop: &RunStop) -> Result<Outcome, String> {
    let mut config = SCRATCH_CONFIG.to_vec();
    let hooks = configured_hooks_off(repo);
    config.extend(hooks.iter().flat_map(|off| ["-c", off.as_str()]));
    if !git::has_committer(repo) {
        config.extend(FALLBACK_IDENTITY);
    }
    let pick = |args: &[&str]| {
        let mut all = config.clone();
        all.push("cherry-pick");
        all.extend(args);
        git::run(Some(dir), &all)
    };
    let (mut landed, mut empty) = (Vec::new(), Vec::new());
    for (n, commit) in what.picks.iter().enumerate() {
        if stop.stopped() {
            return Err(stopped());
        }
        let Err(error) = pick(&[commit]) else {
            landed.push(commit.clone());
            continue;
        };
        let (step, commit) = (n + 1, commit.clone());
        let files = git::conflicts(dir);
        if !files.is_empty() {
            return Ok(Outcome::Stopped {
                step,
                commit,
                files,
                submodules: submodules_in_conflict(dir),
            });
        }
        // Git stops too at a commit that has nothing left to change.
        if nothing_left(dir) && pick(&["--skip"]).is_ok() {
            empty.push(commit);
            continue;
        }
        return Ok(Outcome::Failed {
            step,
            commit,
            error,
        });
    }
    let tip = git::head(dir);
    let mut args = vec!["diff", "--numstat", "-z"];
    args.extend(PLAIN);
    args.extend([what.target.as_str(), tip.as_str(), "--"]);
    let files = parse_numstat(&git::run(Some(repo), &args)?);
    Ok(Outcome::Clean {
        tip,
        files,
        landed,
        empty,
    })
}

fn submodules_in_conflict(dir: &Path) -> Vec<String> {
    let out = git::run(Some(dir), &["ls-files", "-u", "-z"]).unwrap_or_default();
    // `<mode> <blob> <stage>`, a tab, then the name.
    let unmerged = out.split('\0').filter_map(|entry| entry.split_once('\t'));
    let submodules = unmerged.filter(|(how, _)| how.starts_with("160000 "));
    let names: std::collections::BTreeSet<&str> = submodules.map(|(_, name)| name).collect();
    names.into_iter().map(str::to_owned).collect()
}

/// Whether a pick is going on in `dir` that changes nothing.
fn nothing_left(dir: &Path) -> bool {
    let picking = ["rev-parse", "--verify", "-q", "CHERRY_PICK_HEAD"];
    git::run(Some(dir), &picking).is_ok()
        && git::run(Some(dir), &["diff", "--quiet", "HEAD", "--"]).is_ok()
}

fn test(dir: &Path, command: &str, stop: &RunStop) -> Tested {
    match git::run_command(dir, command, &stop.command_stopper()) {
        Err(e) => Tested::NotRun(e),
        Ok((ended, lines)) => match git::verdict_of(&ended) {
            None => Tested::NotRun(stopped()),
            Some(verdict) => Tested::Ran {
                verdict,
                code: ended.code,
                lines,
            },
        },
    }
}
