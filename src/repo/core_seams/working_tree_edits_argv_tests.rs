//! The exact argv untracking a newly ignored path saves (#193). The expectations were taken
//! from the producer before it built typed steps, so building it typed changes no byte of a plan.
use super::*;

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
