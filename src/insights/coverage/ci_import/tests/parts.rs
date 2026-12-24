//! What isn't all of the truth isn't told as it: reports that can't be told apart, archives
//! that hold nothing of the commit, other repositories' imports and other kinds of runs.

use super::*;

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

#[test]
fn a_report_that_cannot_be_settled_leaves_its_files_unknown() -> Result<(), String> {
    let _kept = Kept::new()?;
    // The unit tests ran the line, but whose `src/index.ts` theirs is can't be told.
    let whole = "SF:packages/a/src/index.ts\nDA:5,0\nend_of_record\n\
                 SF:packages/a/src/other.ts\nDA:1,0\nend_of_record\n";
    let unit = "SF:src/index.ts\nDA:5,1\nend_of_record\n";
    let reports: &[_] = &[("e2e/lcov.info", whole), ("unit-a/lcov.info", unit)];
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", reports)])?;
    let tracked = files(&[
        "packages/a/src/index.ts",
        "packages/a/src/other.ts",
        "packages/b/src/index.ts",
    ]);
    let asked = (Path::new(HERE), &builds as &dyn Builds);
    of(fetch(asked, &project(Forge::GitHub), (SHA, &tracked), None))?;
    let (import, source) = kept(SHA)?;
    let report = store::read(&import, &source)?;
    assert!(report.file("packages/a/src/index.ts", "/x").is_none());
    assert!(report.file("packages/a/src/other.ts", "/x").is_some());
    Ok(())
}

#[test]
fn a_file_named_in_several_ways_is_one_file() -> Result<(), String> {
    let _kept = Kept::new()?;
    // Unit and end-to-end tests put together, and two machines'.
    for (one, two) in [
        ("src/lib.rs", "/home/runner/work/r/r/src/lib.rs"),
        (
            "/home/runner/work/r/r/src/lib.rs",
            "/Users/runner/work/r/r/src/lib.rs",
        ),
    ] {
        let text = format!("SF:{one}\nDA:5,0\nend_of_record\nSF:{two}\nDA:5,3\nend_of_record\n");
        let uploaded: &[_] = &[(1, "coverage", &[("lcov.info", text.as_str())] as &[_])];
        of(get(&Recorded::default().run(7, "push", uploaded)?, None))?;
        let (import, source) = kept(SHA)?;
        let report = store::read(&import, &source)?;
        let (file, _) = report.file("src/lib.rs", "/x").ok_or("no file")?;
        assert_eq!(file.lines.get(&5), Some(&3), "{one} {two}");
    }
    Ok(())
}

#[test]
fn an_artifact_with_nothing_of_the_commit_is_not_its_report() -> Result<(), String> {
    let _kept = Kept::new()?;
    let clover =
        "<coverage generated=\"1\"><project><file name=\"/ci/a.php\"/></project></coverage>";
    let elsewhere = "SF:/usr/lib/other.rs\nDA:1,3\nend_of_record\n";
    for report in [("coverage.xml", clover), ("lcov.info", elsewhere)] {
        let uploaded: &[_] = &[(1, "coverage", &[report] as &[_])];
        let builds = Recorded::default().run(7, "push", uploaded)?;
        let none = refused(Refusal::NoReport("coverage".into()), &[]);
        assert_eq!(get(&builds, None), none, "{}", report.0);
        // One that has is taken instead.
        let builds = builds.run(8, "push", &[(2, "lcov", &[("lcov.info", LCOV)])])?;
        assert_eq!(of(get(&builds, None))?.run, 8);
    }
    Ok(())
}

#[test]
fn too_many_source_folders_are_refused_not_tried() -> Result<(), String> {
    let _kept = Kept::new()?;
    let sources = "<source>s</source>".repeat(65);
    let xml = format!(
        "<coverage><sources>{sources}</sources><packages><package><classes>\
         <class filename=\"a.py\"/></classes></package></packages></coverage>"
    );
    let builds =
        Recorded::default().run(7, "push", &[(1, "coverage", &[("coverage.xml", &xml)])])?;
    let failed = get(&builds, None).map_err(|r| r.why);
    assert!(matches!(failed, Err(Refusal::Failed(_))), "{failed:?}");
    Ok(())
}

#[test]
fn an_import_is_of_the_repository_it_was_made_in() -> Result<(), String> {
    let _kept = Kept::new()?;
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", &[("lcov.info", LCOV)])])?;
    of(get(&builds, None))?;
    assert!(kept(SHA).is_ok());
    assert!(store::stored(Path::new("a fork of it"), SHA).is_none());
    Ok(())
}

#[test]
fn what_started_a_run_says_what_it_tested() -> Result<(), String> {
    let _kept = Kept::new()?;
    for (event, evidence, merge) in [
        ("push", Evidence::Inferred, false),
        ("merge_group", Evidence::Inferred, false),
        ("release", Evidence::Inferred, false),
        ("pull_request", Evidence::Unknown, true),
        ("pull_request_target", Evidence::Unknown, false),
        ("workflow_run", Evidence::Unknown, false),
    ] {
        let uploaded: &[_] = &[(1, "coverage", &[("lcov.info", LCOV)] as &[_])];
        let import = of(get(&Recorded::default().run(7, event, uploaded)?, None))?;
        let freshness = import.freshness(SHA);
        assert_eq!(freshness.evidence, evidence, "{event}");
        assert_eq!(import.of_merge(), merge, "{event}");
        assert_eq!(freshness.said.contains("pull request"), merge, "{event}");
    }
    Ok(())
}

#[test]
fn the_same_text_of_two_packages_is_not_a_copy() -> Result<(), String> {
    let _kept = Kept::new()?;
    let text = "SF:src/i.ts\nDA:1,2\nend_of_record\n";
    let reports: &[_] = &[
        ("a/coverage/lcov.info", text),
        ("a/coverage/again.lcov", text),
        ("b/coverage/lcov.info", text),
    ];
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", reports)])?;
    let tracked = files(&["a/src/i.ts", "b/src/i.ts"]);
    let asked = (Path::new(HERE), &builds as &dyn Builds);
    of(fetch(asked, &project(Forge::GitHub), (SHA, &tracked), None))?;
    let (import, source) = kept(SHA)?;
    let report = store::read(&import, &source)?;
    for path in ["a/src/i.ts", "b/src/i.ts"] {
        let (file, _) = report.file(path, "/x").ok_or(path)?;
        assert_eq!(file.lines.get(&1), Some(&2), "{path}");
    }
    Ok(())
}
