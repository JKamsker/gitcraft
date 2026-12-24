//! What puts a stash back, or a snapshot away, and the store a snapshot runs.
use super::*;

/// Popping the stash back, but only while it is still the newest one.
pub(super) fn pop_undo() -> Vec<Vec<String>> {
    [
        vec![expect_ref("refs/stash")],
        ops(&[&["stash", "pop", "--index"]]),
    ]
    .concat()
}

/// Dropping the snapshot again, but only while it is still the newest stash.
pub(super) fn drop_undo() -> Vec<Vec<String>> {
    [
        vec![expect_ref("refs/stash")],
        ops(&[&["stash", "drop", "-q"]]),
    ]
    .concat()
}

/// `git stash store` of a snapshot, as its redo runs it again.
pub(super) fn store_steps(message: &str, commit: &str) -> Vec<Vec<String>> {
    ops(&[&["stash", "store", "-m", message, commit]])
}

/// Applying the patch `file` of what a stash took out of the index, then dropping the stash,
/// after `undo`'s own checks. `base` and `staged` are the trees the patch was made from: redone,
/// the stash is made again from what is staged then, which may be more, and dropping it would
/// lose that.
pub(super) fn reapply_undo(
    undo: &[Vec<String>],
    (base, staged): (&str, &str),
    file: &str,
) -> Vec<Vec<String>> {
    // The check that the stash is still the newest stays first.
    let mut steps: Vec<_> = undo
        .iter()
        .filter(|step| is_expectation(step))
        .cloned()
        .collect();
    steps.extend([
        expect_tree("stash@{0}^1", base),
        expect_tree("stash@{0}^2", staged),
    ]);
    // Both checked before either is applied, so that it isn't left half done.
    steps.extend(ops(&[
        &["apply", "--check", "--whitespace=nowarn", file],
        &["apply", "--cached", "--check", "--whitespace=nowarn", file],
        &["apply", "--whitespace=nowarn", file],
        &["apply", "--cached", "--whitespace=nowarn", file],
        &["stash", "drop", "-q"],
    ]));
    steps
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
