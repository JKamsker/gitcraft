//! The exact argv undoing and redoing a release saves (#193), taken from the producer before it
//! built typed steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

fn plan() -> Plan {
    Plan {
        commit: "c1".to_owned(),
        tag: "v1".to_owned(),
        notes: String::new(),
        bump: Some(release::Bump {
            branch: "-main".to_owned(),
            remote_ref: "refs/heads/main".to_owned(),
            version: "1".to_owned(),
            manifests: Vec::new(),
            changelog: false,
        }),
        sign: false,
        push: None,
        publish: false,
        prerelease: false,
        assets: Vec::new(),
    }
}

#[test]
fn undoing_and_redoing_a_release_save_the_same_argv() {
    let done = Done {
        bump_commit: Some("b1".to_owned()),
        tag_object: Some("o1".to_owned()),
        tag_commit: Some("b1".to_owned()),
        url: None,
    };
    let symref: &[&str] = &["\0expect-symref", "HEAD", "refs/heads/-main"];
    let (back, again) = undo(&plan(), &done);
    assert_eq!(
        back,
        ops(&[
            &["\0expect", "refs/tags/v1", "b1"],
            symref,
            &["\0expect", "refs/heads/-main", "b1"],
            &["tag", "-d", "v1"],
            &["reset", "--keep", "c1"],
        ])
    );
    assert_eq!(
        again,
        ops(&[
            symref,
            &["\0expect", "refs/heads/-main", "c1"],
            &["reset", "--keep", "b1"],
            &["update-ref", "refs/tags/v1", "o1", ""],
        ])
    );
    assert_eq!(read_back(&back)[3..], ["git", "git"]);
    let tag_only = Done {
        bump_commit: None,
        ..done
    };
    assert_eq!(
        undo(&plan(), &tag_only),
        (
            ops(&[&["\0expect", "refs/tags/v1", "b1"], &["tag", "-d", "v1"]]),
            ops(&[&["update-ref", "refs/tags/v1", "o1", ""]])
        )
    );
}
