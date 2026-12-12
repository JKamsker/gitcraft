//! The paths SonarQube reports against the paths Git prints: component keys, Windows
//! separators, spaces, non-ASCII names and CRLF output.
use super::*;
use crate::git::changed_lines::parse;

#[test]
fn component_keys_and_windows_separators_name_repository_paths() {
    let diff = [
        changed("src/win/a.rs", vec![hunk(1, 1, 1, 1)]),
        changed("weird\\name.rs", vec![hunk(1, 1, 1, 1)]),
    ];
    let findings = [
        at("proj:src/win/a.rs", 1),
        at("src\\win\\a.rs", 1),
        at("proj:src\\win\\a.rs", 1),
        at("./src/win/a.rs", 1),
        at("/src/win/a.rs", 1),
        // Another project's prefix is not this one's.
        at("other:src/win/a.rs", 1),
        at("projx:src/win/a.rs", 1),
        // A name that really has a backslash is matched as it is.
        at("weird\\name.rs", 1),
        finding(Some("proj:src/win/a.rs"), None),
    ];
    let got = run(&findings, NEW, &diff, Scope::ChangedLines);
    let first = Ok((0, line(Side::New, 1, true)));
    assert_eq!(
        got,
        [
            first,
            first,
            first,
            first,
            first,
            Err(Reason::NotInDiff),
            Err(Reason::NotInDiff),
            Ok((1, line(Side::New, 1, true))),
            Ok((0, Spot::File)),
        ]
    );
    // Normalized names follow renames on the old side too.
    let renamed = [FileHunks {
        old_path: Some("src/win/old.rs".into()),
        ..changed("src/win/a.rs", vec![hunk(1, 1, 1, 1)])
    }];
    assert_eq!(
        run(
            &[at("proj:src\\win\\old.rs", 1)],
            OLD,
            &renamed,
            Scope::ChangedLines
        ),
        [Ok((0, line(Side::Old, 1, true)))]
    );
}

#[test]
fn an_empty_project_key_strips_nothing() {
    let diff = [changed(":a.rs", vec![hunk(1, 1, 1, 1)])];
    let placement = place(
        &[at(":a.rs", 1)],
        "",
        &of(NEW),
        &diff,
        DIFF,
        Scope::ChangedLines,
    );
    assert_eq!(placement.placed.len(), 1);
    assert_eq!(normalize(":a.rs", ""), ":a.rs");
}

#[test]
fn spaces_and_non_ascii_names_match_quoted_and_raw_output() {
    // `core.quotePath=false` prints UTF-8 as it is; a control character still quotes the name.
    let out = "diff --git a/dir with space/ü.rs b/dir with space/ü.rs\nindex 1..2 100644\n\
               --- a/dir with space/ü.rs\t\n+++ b/dir with space/ü.rs\t\n@@ -1 +1 @@\n-a\n+b\n\
               diff --git \"a/\\303\\251t\\303\\251.rs\" \"b/\\303\\251t\\303\\251.rs\"\n\
               --- \"a/\\303\\251t\\303\\251.rs\"\n+++ \"b/\\303\\251t\\303\\251.rs\"\n\
               @@ -0,0 +1 @@\n+x\n";
    let diff = parse(out);
    assert_eq!(diff.len(), 2);
    let findings = [
        at("dir with space/ü.rs", 1),
        at("été.rs", 1),
        at("ete.rs", 1),
    ];
    assert_eq!(
        run(&findings, NEW, &diff, Scope::ChangedLines),
        [
            Ok((0, line(Side::New, 1, true))),
            Ok((1, line(Side::New, 1, true))),
            Err(Reason::NotInDiff),
        ]
    );
}

#[test]
fn crlf_output_places_findings_like_lf_output() {
    let lf = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n\
              @@ -2,2 +2,3 @@ fn x\n-old\n-old\n+new\n+new\n+new\n@@ -9 +10,0 @@\n-gone\n\
              diff --git a/old.rs b/new.rs\nsimilarity index 100%\nrename from old.rs\n\
              rename to new.rs\n";
    // CRLF in the file contents, and in the whole output (a Windows pipe).
    let content = lf.replace("old\n", "old\r\n").replace("new\n", "new\r\n");
    let output = lf.replace('\n', "\r\n");
    let findings = [
        at("a.rs", 3),
        at("a.rs", 9),
        at("a.rs", 12),
        at("old.rs", 4),
    ];
    let want = run(&findings, OLD, &parse(lf), Scope::ChangedFiles);
    assert_eq!(
        want,
        [
            Ok((0, line(Side::Old, 3, true))),
            Ok((0, line(Side::Old, 9, true))),
            Ok((0, line(Side::New, 12, false))),
            Ok((1, line(Side::New, 4, false))),
        ]
    );
    for text in [content, output] {
        assert_eq!(parse(&text), parse(lf));
        assert_eq!(
            run(&findings, OLD, &parse(&text), Scope::ChangedFiles),
            want
        );
    }
}

#[test]
fn findings_per_file_and_every_finding_accounted_for() {
    let diff = [
        changed("a.rs", vec![hunk(1, 1, 1, 1)]),
        changed("b.rs", vec![hunk(1, 1, 1, 1)]),
    ];
    let findings = [
        at("b.rs", 1),
        at("a.rs", 1),
        at("c.rs", 1),
        finding(Some("b.rs"), None),
    ];
    let placement = place(&findings, "p", &of(NEW), &diff, DIFF, Scope::ChangedLines);
    let in_b: Vec<_> = placement.in_file(1).map(|p| p.finding).collect();
    assert_eq!(in_b, [0, 3]);
    assert_eq!(placement.in_file(0).count(), 1);
    assert_eq!(
        placement.placed.len() + placement.unplaced.len(),
        findings.len()
    );
}
