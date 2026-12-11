//! Which changed file a finding belongs to: renames, swapped names, copies, deleted and binary
//! files.
use super::*;
use crate::git::changed_lines::parse;

#[test]
fn renames_are_followed_from_the_old_name_only() {
    let out = "diff --git a/src/old name.rs b/src/new name.rs\nsimilarity index 90%\n\
               rename from src/old name.rs\nrename to src/new name.rs\n\
               --- a/src/old name.rs\t\n+++ b/src/new name.rs\t\n@@ -2 +2,2 @@\n-x\n+y\n+z\n\
               diff --git a/same.rs b/moved.rs\nsimilarity index 100%\nrename from same.rs\n\
               rename to moved.rs\n";
    let diff = parse(out);
    let base = [
        at("src/old name.rs", 2),
        at("src/old name.rs", 5),
        finding(Some("src/old name.rs"), None),
        at("same.rs", 8),
        at("src/new name.rs", 2),
    ];
    assert_eq!(
        run(&base, OLD, &diff, Scope::ChangedFiles),
        [
            Ok((0, line(Side::Old, 2, true))),
            Ok((0, line(Side::New, 6, false))),
            Ok((0, Spot::File)),
            Ok((1, line(Side::New, 8, false))),
            Err(Reason::NotInDiff),
        ]
    );
    let head = [
        at("src/new name.rs", 3),
        at("src/old name.rs", 2),
        at("moved.rs", 8),
    ];
    assert_eq!(
        run(&head, NEW, &diff, Scope::ChangedLines),
        [
            Ok((0, line(Side::New, 3, true))),
            Err(Reason::NotInDiff),
            Err(Reason::OutsideChanges),
        ]
    );
}

#[test]
fn swapped_names_follow_each_rename() {
    let diff = [
        FileHunks {
            old_path: Some("a.rs".into()),
            ..changed("b.rs", vec![hunk(1, 1, 1, 1)])
        },
        FileHunks {
            old_path: Some("b.rs".into()),
            ..changed("a.rs", vec![hunk(2, 1, 2, 1)])
        },
    ];
    let findings = [at("a.rs", 1), at("b.rs", 2)];
    let want = [
        Ok((0, line(Side::Old, 1, true))),
        Ok((1, line(Side::Old, 2, true))),
    ];
    assert_eq!(run(&findings, OLD, &diff, Scope::ChangedLines), want);
    assert_eq!(
        run(&findings, NEW, &diff, Scope::ChangedLines),
        [Err(Reason::OutsideChanges), Err(Reason::OutsideChanges)]
    );
}

#[test]
fn a_copy_is_not_where_its_source_went() {
    let out = "diff --git a/x.rs b/y.rs\nsimilarity index 95%\ncopy from x.rs\ncopy to y.rs\n\
               --- a/x.rs\n+++ b/y.rs\n@@ -4 +4 @@\n-a\n+b\n";
    let diff = parse(out);
    assert_eq!(
        run(
            &[at("x.rs", 4), at("y.rs", 4)],
            OLD,
            &diff,
            Scope::ChangedFiles
        ),
        [Err(Reason::NotInDiff), Err(Reason::NotInDiff)]
    );
    assert_eq!(
        run(
            &[at("y.rs", 4), at("x.rs", 4)],
            NEW,
            &diff,
            Scope::ChangedLines
        ),
        [Ok((0, line(Side::New, 4, true))), Err(Reason::NotInDiff)]
    );
    // The source changed as well: its own entry takes the base's findings.
    let both = [diff[0].clone(), changed("x.rs", vec![hunk(1, 0, 2, 1)])];
    assert_eq!(
        run(&[at("x.rs", 4)], OLD, &both, Scope::ChangedFiles),
        [Ok((1, line(Side::New, 5, false)))]
    );
}

#[test]
fn deleted_and_binary_files_place_no_lines() {
    let out = "diff --git a/gone.rs b/gone.rs\ndeleted file mode 100644\n--- a/gone.rs\n\
               +++ /dev/null\n@@ -1,3 +0,0 @@\n-a\n-b\n-c\n\
               diff --git a/img.png b/img.png\nBinary files a/img.png and b/img.png differ\n";
    let diff = parse(out);
    let findings = [
        at("gone.rs", 2),
        finding(Some("gone.rs"), None),
        at("img.png", 1),
        finding(Some("img.png"), None),
    ];
    assert_eq!(
        run(&findings, OLD, &diff, Scope::ChangedFiles),
        [
            Err(Reason::FileDeleted),
            Err(Reason::FileDeleted),
            Err(Reason::Binary),
            Ok((1, Spot::File)),
        ]
    );
    // The new revision has no such file.
    assert_eq!(
        run(&findings[..2], NEW, &diff, Scope::ChangedFiles),
        [Err(Reason::NotInDiff), Err(Reason::NotInDiff)]
    );
}
