//! [`of_lines`] against real repositories: the diff gutter's view of a report.
use std::time::{Duration, SystemTime};

use super::*;

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn age(path: &Path, ago: Duration) -> Result<(), String> {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(SystemTime::now() - ago))
        .map_err(|e| e.to_string())
}

const LCOV: &str = "SF:src/lib.rs\nDA:1,3\nDA:2,0\nend_of_record\n";

#[test]
fn a_commit_s_lines_are_classified_only_by_a_report_of_that_commit() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("coverage-lines")?;
    repo.commit("one", &[(".gitignore", Some("lcov.info*\n"))])?;
    let two = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    // No report: every line unknown, and nothing found.
    let none = of_lines(
        repo.path(),
        &Side::Commit(two.clone()),
        "src/lib.rs",
        &[1, 2],
    )?;
    assert_eq!(none.found, None);
    assert!(none.lines.iter().all(|(_, c)| *c == LineCov::Unknown));

    write(&repo.path().join("lcov.info"), LCOV)?;
    write(&repo.path().join("lcov.info.sha"), &two)?;
    let side = Side::Commit(two.clone());
    let cov = of_lines(repo.path(), &side, "src/lib.rs", &[1, 2, 3])?;
    assert_eq!(cov.evidence(), Evidence::Observed);
    assert!(cov.in_report);
    assert_eq!(
        cov.lines,
        [
            (1, LineCov::Covered(3)),
            (2, LineCov::Uncovered),
            (3, LineCov::NotInstrumented)
        ]
    );
    // A file the report doesn't have.
    let other = of_lines(repo.path(), &side, "README.md", &[1])?;
    assert!(!other.in_report);

    // The next commit: the same report is of another revision, so it says nothing.
    let three = repo.commit("three", &[("src/lib.rs", Some("fn a() {\n    2\n}\n"))])?;
    let stale = of_lines(repo.path(), &Side::Commit(three), "src/lib.rs", &[1, 2])?;
    let found = stale.found.as_ref().ok_or("no report")?;
    assert_eq!(found.recorded.as_deref(), Some(two.as_str()));
    assert!(found.freshness.stale.is_some());
    assert_eq!(stale.evidence(), Evidence::Unknown);
    assert!(stale.lines.iter().all(|(_, c)| *c == LineCov::Unknown));
    Ok(())
}

#[test]
fn staged_lines_count_only_when_the_working_tree_holds_the_same_file() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("coverage-index")?;
    let head = repo.commit(
        "one",
        &[
            ("src/lib.rs", Some("fn a() {}\n")),
            (".gitignore", Some("lcov.info*\n")),
        ],
    )?;
    let lib = repo.path().join("src/lib.rs");
    write(&lib, "fn a() {\n    1\n}\n")?;
    repo.git(&["add", "src/lib.rs"])?;
    age(&lib, Duration::from_secs(600))?;
    write(&repo.path().join("lcov.info"), LCOV)?;
    write(&repo.path().join("lcov.info.sha"), &head)?;
    age(&repo.path().join("lcov.info"), Duration::from_secs(300))?;
    let staged = of_lines(repo.path(), &Side::Index, "src/lib.rs", &[1, 2])?;
    assert!(!staged.index_differs);
    assert_eq!(staged.evidence(), Evidence::Inferred);
    assert_eq!(staged.lines[1], (2, LineCov::Uncovered));
    let work = of_lines(repo.path(), &Side::WorkTree, "src/lib.rs", &[1])?;
    assert_eq!(work.lines, [(1, LineCov::Covered(3))]);

    // Edited again after staging: the index isn't what the working tree (and the report) has.
    write(&lib, "fn a() {\n    1\n}\nfn b() {}\n")?;
    age(&lib, Duration::from_secs(400))?;
    let differs = of_lines(repo.path(), &Side::Index, "src/lib.rs", &[1, 2])?;
    assert!(differs.index_differs);
    assert_eq!(differs.evidence(), Evidence::Unknown);
    assert!(differs.lines.iter().all(|(_, c)| *c == LineCov::Unknown));
    // The working tree's own lines are still measured.
    let work = of_lines(repo.path(), &Side::WorkTree, "src/lib.rs", &[2])?;
    assert_eq!(work.lines, [(2, LineCov::Uncovered)]);
    Ok(())
}

#[test]
fn a_report_unchanged_since_the_last_read_is_not_parsed_again() -> Result<(), String> {
    let parses = || super::cache::PARSES.with(std::cell::Cell::get);
    let repo = crate::git::fixture::Repo::new("coverage-cache")?;
    repo.commit("one", &[(".gitignore", Some("lcov.info*\n"))])?;
    let two = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    write(&repo.path().join("lcov.info"), LCOV)?;
    write(&repo.path().join("lcov.info.sha"), &two)?;
    let side = Side::Commit(two.clone());
    let before = parses();
    let first = of_lines(repo.path(), &side, "src/lib.rs", &[1, 2])?;
    assert_eq!(parses(), before + 1);
    // Another file of the same diff, and the same one again: the report is reused.
    let second = of_lines(repo.path(), &side, "src/lib.rs", &[1, 2])?;
    of_lines(repo.path(), &side, "README.md", &[1])?;
    assert_eq!(parses(), before + 1);
    assert_eq!(first, second);
    // A new report (another size): parsed again, and what it says is taken.
    write(
        &repo.path().join("lcov.info"),
        "SF:src/lib.rs\nDA:1,7\nDA:2,1\nend_of_record\n",
    )?;
    let third = of_lines(repo.path(), &side, "src/lib.rs", &[1, 2])?;
    assert_eq!(parses(), before + 2);
    assert_eq!(
        third.lines,
        [(1, LineCov::Covered(7)), (2, LineCov::Covered(1))]
    );
    // The `.sha` is read every time: a report of another commit now is not applied.
    write(&repo.path().join("lcov.info.sha"), "fedcba9876543210")?;
    let stale = of_lines(repo.path(), &side, "src/lib.rs", &[1])?;
    assert_eq!(parses(), before + 2);
    assert_eq!(stale.evidence(), Evidence::Unknown);
    Ok(())
}

/// A path for the staged test's `sh` command, quoted.
fn sh_path(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    crate::remote::sh_quote(path.strip_prefix("//?/").unwrap_or(&path))
}

#[test]
fn a_report_of_the_staged_tree_counts_for_staged_lines_until_staged_again() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("coverage-staged-tree")?;
    let lib = repo.path().join("src/lib.rs");
    repo.commit(
        "one",
        &[
            ("src/lib.rs", Some("fn a() {}\n")),
            (".gitignore", Some("lcov.info*\n")),
        ],
    )?;
    write(&lib, "fn a() {\n    1\n}\n")?;
    repo.git(&["add", "src/lib.rs"])?;
    // Edited again after staging: a report of HEAD says nothing of the staged lines then.
    write(&lib, "fn a() {\n    1\n}\nfn b() {}\n")?;
    // The staged test writes the report and the tree it tested beside it, as a user's command
    // would, out of its disposable snapshot.
    let (report, sidecar) = (
        repo.path().join("lcov.info"),
        repo.path().join("lcov.info.sha"),
    );
    let command = format!(
        "printf 'SF:src/lib.rs\\nDA:1,3\\nDA:2,0\\nend_of_record\\n' > {} && \
         printf 'tree %s\\n' \"$(git rev-parse 'HEAD^{{tree}}')\" > {}",
        sh_path(&report),
        sh_path(&sidecar),
    );
    let run = crate::git::test_staged(repo.path(), &command, &crate::git::RunStop::default())?;
    assert_eq!(run.ended.code, Some(0), "{:?}", run.lines);
    let text = std::fs::read_to_string(&sidecar).map_err(|e| e.to_string())?;
    assert_eq!(text.trim(), format!("tree {}", run.key.tree));

    let staged = of_lines(repo.path(), &Side::Index, "src/lib.rs", &[1, 2])?;
    assert_eq!(staged.staged, Some(true));
    assert!(!staged.index_differs);
    assert_eq!(staged.evidence(), Evidence::Observed);
    let found = staged.found.as_ref().ok_or("no report")?;
    assert_eq!(found.tree.as_deref(), Some(run.key.tree.as_str()));
    assert_eq!(found.recorded, None);
    assert_eq!(
        staged.lines,
        [(1, LineCov::Covered(3)), (2, LineCov::Uncovered)]
    );
    // Not a report of any commit: the working tree's lines (and a commit's) stay unknown.
    let work = of_lines(repo.path(), &Side::WorkTree, "src/lib.rs", &[1])?;
    assert_eq!((work.staged, work.evidence()), (None, Evidence::Unknown));

    // Staged again: what is staged isn't what was measured, so it is stale.
    repo.git(&["add", "src/lib.rs"])?;
    let restaged = of_lines(repo.path(), &Side::Index, "src/lib.rs", &[1, 2])?;
    assert_eq!(restaged.staged, Some(false));
    assert_eq!(restaged.evidence(), Evidence::Unknown);
    let found = restaged.found.as_ref().ok_or("no report")?;
    assert!(found.freshness.stale.is_some());
    assert!(restaged.lines.iter().all(|(_, c)| *c == LineCov::Unknown));
    // Staging exactly the tested content again makes it current again: it is bound to the
    // tree, not to when it was staged.
    write(&lib, "fn a() {\n    1\n}\n")?;
    repo.git(&["add", "src/lib.rs"])?;
    let again = of_lines(repo.path(), &Side::Index, "src/lib.rs", &[2])?;
    assert_eq!(again.staged, Some(true));
    assert_eq!(again.lines, [(2, LineCov::Uncovered)]);
    Ok(())
}

#[test]
fn a_malformed_or_foreign_staged_tree_is_never_taken_as_current() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("coverage-staged-malformed")?;
    let head = repo.commit(
        "one",
        &[
            ("src/lib.rs", Some("fn a() {\n    1\n}\n")),
            (".gitignore", Some("lcov.info*\n")),
        ],
    )?;
    let tree = repo.tree("HEAD")?;
    write(&repo.path().join("lcov.info"), LCOV)?;
    let sidecar = repo.path().join("lcov.info.sha");
    let index = |text: &str| -> Result<LinesCoverage, String> {
        write(&sidecar, text)?;
        of_lines(repo.path(), &Side::Index, "src/lib.rs", &[1])
    };
    // The index holds HEAD's tree here: recorded in full, it is current.
    assert_eq!(index(&format!("tree {tree}\n"))?.staged, Some(true));
    // Abbreviated, not hex, or two different trees: no tree recorded, and with no commit
    // either the revision is unknown.
    let other = "0123456789abcdef0123456789abcdef01234567";
    for text in [
        format!("tree {}\n", &tree[..12]),
        "tree zzzz\n".to_owned(),
        "tree\n".to_owned(),
        format!("tree {tree}\ntree {other}\n"),
    ] {
        let cov = index(&text)?;
        let found = cov.found.as_ref().ok_or("no report")?;
        assert_eq!((cov.staged, found.tree.as_deref()), (None, None), "{text}");
        assert_eq!(cov.evidence(), Evidence::Unknown, "{text}");
    }
    // A commit's id, or a tree this repository doesn't have: not what is staged.
    for id in [head.as_str(), other] {
        let cov = index(&format!("tree {id}\n"))?;
        assert_eq!(cov.staged, Some(false), "{id}");
        assert_eq!(cov.lines, [(1, LineCov::Unknown)]);
    }
    // A malformed tree line beside HEAD's id: judged as a report of HEAD, as before.
    let cov = index(&format!("{head}\ntree nope\n"))?;
    let found = cov.found.as_ref().ok_or("no report")?;
    assert_eq!(found.recorded.as_deref(), Some(head.as_str()));
    assert_eq!((cov.staged, cov.index_differs), (None, false));
    // A commit's diff is judged by the commit line alone, whatever tree is recorded.
    let commit = Side::Commit(head.clone());
    write(&sidecar, &format!("tree {tree}\n{head}\n"))?;
    let cov = of_lines(repo.path(), &commit, "src/lib.rs", &[1])?;
    assert_eq!((cov.staged, cov.evidence()), (None, Evidence::Observed));
    write(&sidecar, &format!("tree {tree}\n"))?;
    let cov = of_lines(repo.path(), &commit, "src/lib.rs", &[1])?;
    assert_eq!((cov.staged, cov.evidence()), (None, Evidence::Unknown));
    Ok(())
}
