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
