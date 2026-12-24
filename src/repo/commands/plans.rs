//! The steps of the tab's everyday commands (checking out, pulling, going on with what stopped,
//! committing), and how they are undone.
use super::remote_start;
use crate::repo::actions::BranchRef;
use crate::repo::operations::{expect_ref, expect_ref_at, expect_symref};
use crate::repo::{Undo, ops};

/// Checks out `target`. `--`: a name that is no branch (any more) must not be taken for a file
/// to discard the changes of.
pub(super) fn checkout_steps(target: &str) -> Vec<Vec<String>> {
    ops(&[&["checkout", "--no-overwrite-ignore", target, "--"]])
}

/// How checking out `target` from `previous` is undone.
pub(super) fn checkout_undo(previous: &str, target: &str) -> Undo {
    if previous.is_empty() {
        return Undo::None;
    }
    Undo::Custom {
        undo: checkout_steps(previous),
        redo: checkout_steps(target),
    }
}

/// Checks out `remote_branch` as the new branch `local`, named here, so that it is the branch
/// undo deletes, whatever git would make of it.
pub(super) fn checkout_remote_steps(local: &str, remote_branch: &str) -> Vec<Vec<String>> {
    ops(&[&[
        "checkout",
        "--no-overwrite-ignore",
        "-b",
        local,
        "--track",
        &remote_start(remote_branch),
        "--",
    ]])
}

/// How checking out `remote_branch` as the new branch `local` from `previous` is undone: back to
/// `previous`, and the branch deleted. With `-d`, which keeps it if commits were made on it since
/// (elsewhere: undoing a commit made here comes first), as they are on no other branch.
pub(in crate::repo) fn checkout_remote_undo(
    previous: &str,
    local: &str,
    remote_branch: &str,
) -> Undo {
    if previous.is_empty() {
        return Undo::None;
    }
    Undo::Custom {
        undo: ops(&[
            &["checkout", "--no-overwrite-ignore", previous, "--"],
            &["branch", "-d", local],
        ]),
        redo: checkout_remote_steps(local, remote_branch),
    }
}

/// How checking out and pulling `branch` (which was at `was`) from `previous` is undone: back to
/// `previous`, and the branch put back, but not over commits made on it since the pull.
pub(in crate::repo) fn checkout_pull_undo(
    previous: &str,
    branch: &str,
    was: &str,
    run: &[Vec<String>],
) -> Undo {
    if previous.is_empty() {
        return Undo::None;
    }
    // Git doesn't force-update the branch that is checked out, which `branch` is again when it
    // was before; `--keep` puts it back without losing uncommitted changes.
    let put_back: &[&str] = if previous == branch {
        &["reset", "--keep", was]
    } else {
        &["branch", "-f", branch, was]
    };
    Undo::Custom {
        undo: [expect_ref(&BranchRef::local(branch).full())]
            .into_iter()
            .chain(ops(&[
                &["checkout", "--no-overwrite-ignore", previous, "--"],
                put_back,
            ]))
            .collect(),
        redo: run.to_vec(),
    }
}

/// Bind the cached before-tip used by undo before checking out or pulling. Redo keeps
/// this same guard, so an external advance cannot become an undoable old snapshot.
pub(in crate::repo) fn checkout_pull_steps(branch: &str, was: &str) -> Vec<Vec<String>> {
    [
        vec![expect_ref_at(&BranchRef::local(branch).full(), was)],
        ops(&[
            &["checkout", "--no-overwrite-ignore", branch, "--"],
            &["pull", "--ff-only"],
        ]),
    ]
    .concat()
}

/// Checks out `branch` (still at `was`) and fast-forwards it to `remote` (a full ref) as fetched,
/// the state its pill showed. A `--squash` in the branch's `mergeOptions` would leave it where it
/// was, and a merge overwrites ignored files unless told not to.
pub(super) fn checkout_fast_forward_steps(
    branch: &str,
    was: &str,
    remote: &str,
) -> Vec<Vec<String>> {
    [
        vec![expect_ref_at(&BranchRef::local(branch).full(), was)],
        ops(&[
            &["checkout", "--no-overwrite-ignore", branch, "--"],
            &[
                "merge",
                "--ff-only",
                "--no-squash",
                "--no-overwrite-ignore",
                remote,
            ],
        ]),
    ]
    .concat()
}

/// Makes `branch` track the branch `name` of `remote` through its config.
pub(super) fn track_steps(branch: &str, remote: &str, name: &str) -> Vec<Vec<String>> {
    ops(&[
        &["config", &format!("branch.{branch}.remote"), remote],
        &[
            "config",
            &format!("branch.{branch}.merge"),
            &format!("refs/heads/{name}"),
        ],
    ])
}

/// Goes on with the `command` (`rebase`, `am`) that stopped, everything staged first if asked.
pub(super) fn continue_steps(command: &str, stage_all: bool) -> Vec<Vec<String>> {
    let mut steps = Vec::new();
    if stage_all {
        steps.extend(ops(&[&["add", "-A"]]));
    }
    steps.extend(ops(&[&[command, "--continue"]]));
    steps
}

/// What a commit from the commit box is made with.
pub(super) struct CommitBox<'a> {
    pub(super) summary: &'a str,
    pub(super) body: &'a str,
    pub(super) amend: bool,
    pub(super) sign_off: bool,
    pub(super) stage_all: bool,
    /// Where a Gerrit change is amended, which keeps its id: the checked-out branch (see
    /// `RepoTab::checked_out_ref`) and its commit.
    pub(super) gerrit: Option<(&'a str, &'a str)>,
}

impl CommitBox<'_> {
    pub(super) fn steps(&self) -> Vec<Vec<String>> {
        let gerrit = self.gerrit.filter(|_| self.amend);
        let mut commit = Vec::new();
        if gerrit.is_some() {
            commit.push(crate::gerrit::AMEND);
        }
        commit.push("commit");
        if self.amend {
            commit.push("--amend");
        }
        if self.sign_off {
            commit.push("--signoff");
        }
        commit.extend(["-m", self.summary]);
        if !self.body.is_empty() {
            commit.extend(["-m", self.body]);
        }
        let mut steps = Vec::new();
        if let Some((branch, head)) = gerrit {
            steps.push(expect_symref("HEAD", branch));
            steps.push(expect_ref_at("HEAD", head));
        }
        if self.stage_all {
            steps.extend(ops(&[&["add", "-A"]]));
        }
        steps.extend(ops(&[&commit]));
        steps
    }
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
