//! The exact argv the diff header's button for the whole file saves (#193). The expectations
//! were taken from the producer before it built typed steps, so building it typed changes no
//! byte of a plan.
use super::*;
use crate::git::StatusFile;

fn file(path: &str, area: Area) -> StatusFile {
    StatusFile {
        path: path.to_owned(),
        old_path: None,
        code: 'M',
        area,
    }
}

#[test]
fn staging_the_whole_file_saves_the_same_argv() {
    for area in [Area::Unstaged, Area::Untracked, Area::Conflicted] {
        for path in ["a/[ab].txt", "-x", "\0expect"] {
            assert_eq!(
                whole_file_steps("h1", &file(path, area)),
                super::super::ops(&[&["--literal-pathspecs", "add", "--", path]])
            );
        }
    }
}

#[test]
fn unstaging_the_whole_file_saves_the_same_argv() {
    let staged = file("a/*.rs", Area::Staged);
    assert_eq!(
        whole_file_steps("h1", &staged),
        super::super::ops(&[&["restore", "--staged", "--", ":(literal)a/*.rs"]])
    );
    // Before the first commit: no HEAD to restore from.
    assert_eq!(
        whole_file_steps("", &staged),
        super::super::ops(&[&["rm", "--cached", "-q", "--", ":(literal)a/*.rs"]])
    );
}

/// Every step the whole-file button saves reads back as Git, also with paths that look like
/// markers or options: none is taken for an internal step.
#[test]
fn every_saved_step_reads_back_as_git() {
    use crate::repo::operations::is_expectation;
    for area in [Area::Staged, Area::Unstaged, Area::Conflicted] {
        for (head, path) in [("", "\0expect"), ("h1", "-x"), ("h1", "\0try")] {
            for step in &whole_file_steps(head, &file(path, area)) {
                let git = step.first().is_some_and(|word| !word.starts_with('\0'));
                assert!(git && !is_expectation(step), "{step:?}");
            }
        }
    }
}
