//! The exact argv untracking a newly ignored path saves (#193). The expectations were taken
//! from the producer before it built typed steps, so building it typed changes no byte of a plan.
use super::*;
use crate::repo::ops;

#[test]
fn untracking_an_ignored_path_saves_the_same_argv() {
    for path in ["build", "a/[ab].txt", "-x", "\0expect", "dir ä/"] {
        assert_eq!(
            untrack_steps(path),
            ops(&[&[
                "--literal-pathspecs",
                "rm",
                "-r",
                "--cached",
                "--quiet",
                "--",
                path,
            ]])
        );
    }
}

/// Every step untracking a path saves reads back as Git, also with paths that look like markers
/// or options: none is taken for an internal step.
#[test]
fn every_saved_step_reads_back_as_git() {
    use crate::repo::operations::is_expectation;
    for step in ["-x", "\0expect"].into_iter().flat_map(untrack_steps) {
        let git = step.first().is_some_and(|word| !word.starts_with('\0'));
        assert!(git && !is_expectation(&step), "{step:?}");
    }
}
