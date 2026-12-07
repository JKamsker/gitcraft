//! What deleting branches runs, and how it is undone and redone.

use crate::git::Branch;
use crate::repo::branch_cleanup::Candidate;
use crate::repo::operations::{expect_ref, expect_ref_at};
use crate::repo::{Undo, ops};

/// What deleting a branch runs (`plain` with `-d`, `forced` with `-D` when that refuses) and
/// how it is undone and redone.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Deletion {
    pub plain: Vec<Vec<String>>,
    pub forced: Vec<Vec<String>>,
    pub undo: Vec<Vec<String>>,
    pub redo: Vec<Vec<String>>,
}

/// Making `b` again where it was.
fn restore(b: &Branch) -> Vec<Vec<String>> {
    ops(&[&["branch", "--", &b.name, &b.target]])
}

/// `steps`, only while `b` is where the menu saw it: commits made on it since (in the terminal,
/// while the dialog is open) are not what was asked to be deleted, nor what undoing would bring
/// back.
fn guarded(b: &Branch, steps: Vec<Vec<String>>) -> Vec<Vec<String>> {
    [
        vec![expect_ref_at(&format!("refs/heads/{}", b.name), &b.target)],
        steps,
    ]
    .concat()
}

/// Deleting `b` here.
pub(super) fn delete_here(b: &Branch) -> Deletion {
    let delete = |flag: &str| guarded(b, ops(&[&["branch", flag, "--", &b.name]]));
    Deletion {
        plain: delete("-d"),
        forced: delete("-D"),
        undo: restore(b),
        redo: redo_delete(&b.name, ops(&[&["branch", "-D", "--", &b.name]])),
    }
}

/// Deleting `b` here and `name` on `remote`, which was at `tracked` when last fetched. `track`
/// makes `b` track it again.
pub(super) fn delete_with_remote(
    b: &Branch,
    remote: &str,
    name: &str,
    tracked: &str,
    track: Vec<Vec<String>>,
) -> Deletion {
    let delete = |flag: &str| guarded(b, delete_both(flag, &b.name, remote, name, tracked));
    // Undo pushes the remote branch back where it was and tracks it again.
    let refspec = format!("{tracked}:refs/heads/{name}");
    Deletion {
        plain: delete("-d"),
        forced: delete("-D"),
        undo: delete_both_undo(restore(b), remote, &refspec, track),
        redo: redo_delete(&b.name, delete("-D")),
    }
}

/// Redoing the delete of `branch` with `steps` (`-D`): only while the branch is where undoing put
/// it back. Commits it got since (in the terminal) are on no other branch, and `-D` would drop
/// them along with the branch's reflog.
pub(in crate::repo) fn redo_delete(branch: &str, steps: Vec<Vec<String>>) -> Vec<Vec<String>> {
    [expect_ref(&format!("refs/heads/{branch}"))]
        .into_iter()
        .chain(steps)
        .collect()
}

/// How deleting a branch here and on `remote` is undone: `refspec` (`<commit>:refs/heads/x`)
/// pushed back first, then the branch made again with `restore` and set to track it with
/// `track`. The push is what can fail (offline, signed out): first, it leaves nothing done, and
/// undoing again later works. After the branch here, it would leave that made, and undoing again
/// would stop at making it again, never pushing back the remote one.
fn delete_both_undo(
    restore: Vec<Vec<String>>,
    remote: &str,
    refspec: &str,
    track: Vec<Vec<String>>,
) -> Vec<Vec<String>> {
    [ops(&[&["push", remote, refspec]]), restore, track].concat()
}

/// Deleting the branch `branch` (with `flag`, `-d` or `-D`) and `name` on `remote`, which was at
/// `expected` when last fetched.
fn delete_both(
    flag: &str,
    branch: &str,
    remote: &str,
    name: &str,
    expected: &str,
) -> Vec<Vec<String>> {
    let remote_ref = format!("refs/heads/{name}");
    // Only while the remote branch is where it was last fetched: commits pushed to it since (by
    // someone else) are not this branch's to throw away.
    let lease = format!("--force-with-lease={remote_ref}:{expected}");
    let here = ops(&[&["branch", flag, "--", branch]]);
    let there = ops(&[&["push", &lease, remote, "--delete", &remote_ref]]);
    // `-d` refuses before anything is gone, so it goes first. `-D` doesn't: the push, which can
    // be refused, goes first, or a refusal would leave the branch's unmerged commits deleted
    // here, with nothing to undo (a failed operation has no undo).
    if flag == "-d" {
        [here, there].concat()
    } else {
        [there, here].concat()
    }
}

/// How many branches one git command deletes or pushes back at most: a command line has a
/// length limit (32 767 characters on Windows).
const BATCH: usize = 150;

/// Deleting the branches `chosen` here, and with `on_remote` the branches they track there too,
/// as one undoable operation: `(steps, undo)`.
///
/// A failed operation has no undo, so whatever could refuse is asked before anything is
/// deleted: every branch must still be where it was offered; `git branch -f <it> <its commit>`,
/// which changes nothing, must go through (git refuses it, as it refuses `-D`, for a branch
/// checked out, rebased or bisected in any worktree); and every remote's push must go through
/// as a dry run (each remote branch where it was last fetched). Then the remote branches go,
/// one atomic push per remote, then the branches here with `-D`: the chosen ones may be
/// squash-merged or stale, which `-d` refuses. Undo pushes the remote ones back, makes the
/// branches again and has them track what they tracked.
pub(in crate::repo) fn delete_many(
    chosen: &[&Candidate],
    on_remote: bool,
) -> (Vec<Vec<String>>, Undo) {
    let guards: Vec<Vec<String>> = chosen
        .iter()
        .map(|c| expect_ref_at(&format!("refs/heads/{}", c.name), &c.target))
        .collect();
    let remotes = if on_remote {
        by_remote(chosen)
    } else {
        Vec::new()
    };
    let probes = chosen
        .iter()
        .flat_map(|c| ops(&[&["branch", "-f", "--", &c.name, &c.target]]));
    let mut dry = Vec::new();
    let mut there = Vec::new();
    let mut back = Vec::new();
    for (remote, list) in &remotes {
        for part in list.chunks(BATCH) {
            let push = push_delete(remote, part);
            let mut trial = push.clone();
            trial.insert(1, "--dry-run".to_owned());
            dry.push(trial);
            there.push(push);
            back.push(push_back(remote, part));
        }
    }
    let guards: Vec<Vec<String>> = guards.into_iter().chain(probes).chain(dry).collect();
    let names: Vec<&str> = chosen.iter().map(|c| c.name.as_str()).collect();
    let here: Vec<Vec<String>> = names
        .chunks(BATCH)
        .map(|part| {
            ["branch", "-D", "--"]
                .into_iter()
                .chain(part.iter().copied())
                .map(str::to_owned)
                .collect()
        })
        .collect();
    let steps = [guards, there, here].concat();
    let restore = chosen
        .iter()
        .flat_map(|c| ops(&[&["branch", "--", &c.name, &c.target]]));
    let track = chosen.iter().flat_map(|c| c.track.iter().cloned());
    let undo: Vec<Vec<String>> = back.into_iter().chain(restore).chain(track).collect();
    // Redone only while every branch is where undoing put it back (see `redo_delete`).
    let redo = chosen
        .iter()
        .map(|c| expect_ref(&format!("refs/heads/{}", c.name)))
        .chain(steps.iter().cloned())
        .collect();
    (steps, Undo::Custom { undo, redo })
}

/// A branch on a remote to delete: its name there and its last fetched commit.
type RemoteBranch<'a> = (&'a str, &'a str);

/// The remote branches of `chosen`, by remote, in the order first met.
fn by_remote<'a>(chosen: &[&'a Candidate]) -> Vec<(&'a str, Vec<RemoteBranch<'a>>)> {
    let mut remotes: Vec<(&str, Vec<RemoteBranch>)> = Vec::new();
    for (remote, name, at) in chosen.iter().filter_map(|c| c.remote.as_ref()) {
        let item = (name.as_str(), at.as_str());
        match remotes.iter_mut().find(|(r, _)| r == remote) {
            Some((_, list)) => list.push(item),
            None => remotes.push((remote.as_str(), vec![item])),
        }
    }
    remotes
}

/// One atomic push deleting `list` on `remote`, each only where it was last fetched.
fn push_delete(remote: &str, list: &[RemoteBranch]) -> Vec<String> {
    let leases = list
        .iter()
        .map(|(name, at)| format!("--force-with-lease=refs/heads/{name}:{at}"));
    let refs = list.iter().map(|(name, _)| format!("refs/heads/{name}"));
    ["push", "--atomic"]
        .into_iter()
        .map(str::to_owned)
        .chain(leases)
        .chain([remote.to_owned(), "--delete".to_owned()])
        .chain(refs)
        .collect()
}

/// One atomic push putting `list` back on `remote` where they were.
fn push_back(remote: &str, list: &[RemoteBranch]) -> Vec<String> {
    let specs = list
        .iter()
        .map(|(name, at)| format!("{at}:refs/heads/{name}"));
    ["push", "--atomic", remote]
        .into_iter()
        .map(str::to_owned)
        .chain(specs)
        .collect()
}

#[cfg(test)]
#[path = "plans_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
