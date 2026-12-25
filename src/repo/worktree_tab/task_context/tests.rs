//! The task contexts' files and how a saved one stands against the repository, on real
//! repositories in temporary folders: saving and reading back, a branch that moved or is gone,
//! pins renamed or missing, two worktrees of one repository, and files that can't be read.

use std::path::{Path, PathBuf};

use super::check::{self, Branch, Pin};
use super::store::{self, Problem, Task};
use super::{Draft, refname};
use crate::git::stack::test_repo::TestRepo;

fn task(pins: &[&str]) -> Task {
    Task {
        next_step: "Parser failure reproduced; next inspect ReadHeader.".to_owned(),
        commands: vec!["cargo test parser::header".to_owned()],
        pins: pins.iter().map(|p| (*p).to_owned()).collect(),
        issue: "https://example.com/issues/12".to_owned(),
        ..Task::default()
    }
}

/// Saves `task` for `branch` of `repo`, at the branch's tip now.
fn save(repo: &Path, branch: &str, task: Task) -> Result<store::Saved, String> {
    let folder = store::folder(repo)?;
    let name = refname(branch);
    let tip = check::tip(repo, &name);
    store::save(&folder, &name, tip, repo, task, 1_700_000_000)?.ok_or("nothing saved".into())
}

fn load(repo: &Path, branch: &str) -> Result<Option<store::Saved>, String> {
    let folder = store::folder(repo)?;
    store::load(&folder, &refname(branch)).map_err(|p| format!("{p:?}"))
}

#[test]
fn a_saved_context_reads_back_as_it_was_saved_with_the_tip() -> Result<(), String> {
    let repo = TestRepo::new("task round trip")?;
    let tip = repo.tip("HEAD")?;
    let saved = save(repo.path(), "main", task(&["base.txt"]))?;
    assert_eq!(saved.tip.as_deref(), Some(tip.as_str()));
    let back = load(repo.path(), "main")?.ok_or("not read back")?;
    assert_eq!(back, saved);
    assert_eq!(back.task, task(&["base.txt"]));
    // Kept with the repository's own data, not in the working tree.
    let folder = store::folder(repo.path())?;
    assert!(folder.ends_with(".git/gitcraft/tasks"), "{folder:?}");
    let status = repo.git(&["status", "--porcelain"])?;
    assert_eq!(status.trim(), "");
    // Nothing for another branch, and nothing left behind by the write.
    assert_eq!(load(repo.path(), "other")?, None);
    let names: Vec<_> = std::fs::read_dir(&folder)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    let fresh = check::check(repo.path(), &back, Some(repo.path()));
    assert_eq!(fresh.branch, Branch::Unchanged);
    assert_eq!(
        fresh.pins,
        [("base.txt".to_owned(), Pin::Committed { file: true })]
    );
    Ok(())
}

#[test]
fn saving_nothing_removes_the_context() -> Result<(), String> {
    let repo = TestRepo::new("task empty")?;
    save(repo.path(), "main", task(&[]))?;
    let folder = store::folder(repo.path())?;
    let name = refname("main");
    let kept = store::save(&folder, &name, None, repo.path(), Task::default(), 1)?;
    assert_eq!(kept, None);
    assert_eq!(load(repo.path(), "main")?, None);
    // Removing what isn't there is fine.
    store::delete(&folder, &name)?;
    Ok(())
}

#[test]
fn a_branch_that_moved_says_by_how_much_or_that_it_was_rewritten() -> Result<(), String> {
    let repo = TestRepo::new("task moved")?;
    let saved = save(repo.path(), "main", task(&["base.txt"]))?;
    repo.commit("a.txt", "a\n", "a")?;
    let tip = repo.commit("b.txt", "b\n", "b")?;
    let fresh = check::check(repo.path(), &saved, None);
    assert_eq!(
        fresh.branch,
        Branch::Moved {
            to: tip.clone(),
            commits: Some(2)
        }
    );
    assert_eq!(fresh.tip.as_deref(), Some(tip.as_str()));
    // History rewritten: where it was saved is no longer an ancestor.
    let saved = save(repo.path(), "main", task(&["base.txt"]))?;
    repo.git(&["reset", "-q", "--hard", "HEAD~1"])?;
    repo.commit("c.txt", "c\n", "c")?;
    let fresh = check::check(repo.path(), &saved, None);
    assert!(
        matches!(fresh.branch, Branch::Moved { commits: None, .. }),
        "{fresh:?}"
    );
    Ok(())
}

#[test]
fn a_deleted_branch_is_gone_and_its_pins_unknown() -> Result<(), String> {
    let repo = TestRepo::new("task gone")?;
    repo.branch("topic", "main")?;
    let saved = save(repo.path(), "topic", task(&["base.txt"]))?;
    repo.checkout("main")?;
    repo.git(&["branch", "-q", "-D", "topic"])?;
    let fresh = check::check(repo.path(), &saved, None);
    assert_eq!(fresh.branch, Branch::Gone);
    assert_eq!(fresh.tip, None);
    assert_eq!(fresh.pins, [("base.txt".to_owned(), Pin::Unknown)]);
    // The context itself stays, for a branch of that name made again.
    assert!(load(repo.path(), "topic")?.is_some());
    Ok(())
}

#[test]
fn pins_renamed_removed_or_not_committed_are_told_apart() -> Result<(), String> {
    let repo = TestRepo::new("task pins")?;
    repo.commit("src/parser.rs", "fn read_header() {}\n", "parser")?;
    repo.commit("src/old.rs", "gone\n", "old")?;
    let pins = [
        "src/parser.rs",
        "src/old.rs",
        "src",
        "notes ✓.md",
        "base.txt",
    ];
    let saved = save(repo.path(), "main", task(&pins))?;
    repo.git(&["mv", "src/parser.rs", "src/header.rs"])?;
    repo.git(&["rm", "-q", "src/old.rs"])?;
    repo.git(&["commit", "-q", "-m", "rename and remove"])?;
    std::fs::write(repo.path().join("notes ✓.md"), "draft\n").map_err(|e| e.to_string())?;
    let fresh = check::check(repo.path(), &saved, Some(repo.path()));
    let expected = [
        ("src/parser.rs", Pin::Renamed("src/header.rs".to_owned())),
        ("src/old.rs", Pin::Missing),
        ("src", Pin::Committed { file: false }),
        ("notes ✓.md", Pin::Uncommitted),
        ("base.txt", Pin::Committed { file: true }),
    ];
    let expected: Vec<(String, Pin)> = (expected.into_iter())
        .map(|(p, s)| (p.to_owned(), s))
        .collect();
    assert_eq!(fresh.pins, expected);
    // Seen from where the branch isn't checked out, an uncommitted file isn't there.
    let elsewhere = check::check(repo.path(), &saved, None);
    assert_eq!(elsewhere.pins[3].1, Pin::Missing);
    Ok(())
}

#[test]
fn worktrees_of_one_repository_share_their_contexts() -> Result<(), String> {
    let repo = TestRepo::new("task worktrees")?;
    repo.branch("topic", "main")?;
    repo.checkout("main")?;
    let other = scratch("task worktrees linked")?;
    let linked = other.join("linked ✓");
    repo.git(&["worktree", "add", "-q", &linked.to_string_lossy(), "topic"])?;
    assert_eq!(store::folder(repo.path())?, store::folder(&linked)?);
    std::fs::write(linked.join("wip.rs"), "wip\n").map_err(|e| e.to_string())?;
    let saved = save(&linked, "topic", task(&["wip.rs"]))?;
    let seen = load(repo.path(), "topic")?.ok_or("not shared")?;
    assert_eq!(seen, saved);
    assert_eq!(seen.worktree, linked.display().to_string());
    // From the main worktree, checked against the worktree that has the branch.
    let fresh = check::check(repo.path(), &seen, Some(&linked));
    assert_eq!(fresh.pins, [("wip.rs".to_owned(), Pin::Uncommitted)]);
    let listed = store::list(&store::folder(repo.path())?);
    assert_eq!(
        listed.get("refs/heads/topic").map(String::as_str),
        Some(task(&[]).next_step.as_str())
    );
    repo.git(&["worktree", "remove", "--force", &linked.to_string_lossy()])?;
    let _ = std::fs::remove_dir_all(&other);
    Ok(())
}

#[test]
fn damaged_foreign_and_newer_files_are_reported_not_taken_for_empty() -> Result<(), String> {
    let repo = TestRepo::new("task damaged")?;
    save(repo.path(), "main", task(&[]))?;
    let folder = store::folder(repo.path())?;
    let name = refname("main");
    let file = store::file_of(&folder, &name);
    let write = |text: &str| std::fs::write(&file, text).map_err(|e| e.to_string());
    write("{ \"version\": 1, \"refname\": ")?;
    assert!(matches!(
        store::load(&folder, &name),
        Err(Problem::Damaged(_))
    ));
    write(r#"{"version": 1, "refname": "refs/heads/other", "tip": null, "saved": 1}"#)?;
    assert!(matches!(
        store::load(&folder, &name),
        Err(Problem::Damaged(_))
    ));
    write(r#"{"version": 7, "refname": "refs/heads/main", "steps": []}"#)?;
    assert_eq!(store::load(&folder, &name), Err(Problem::Newer(7)));
    // The switcher lists none of them.
    assert!(store::list(&folder).is_empty());
    // Too large to be a context.
    write(&" ".repeat(300 * 1024))?;
    assert!(matches!(
        store::load(&folder, &name),
        Err(Problem::Damaged(_))
    ));
    // An older file without the later fields reads, with them empty.
    write(r#"{"version": 1, "refname": "refs/heads/main", "tip": null, "saved": 5}"#)?;
    let read = store::load(&folder, &name).map_err(|p| format!("{p:?}"))?;
    assert_eq!(read.map(|s| s.task), Some(Task::default()));
    Ok(())
}

#[test]
fn pins_and_commands_are_tidied_when_saved() {
    for (typed, pin) in [
        ("src/a.rs", Some("src/a.rs")),
        ("  ./src//a.rs/ ", Some("src/a.rs")),
        ("src\\win\\a.rs", Some("src/win/a.rs")),
        ("../outside", None),
        ("src/../../x", None),
        ("/etc/passwd", None),
        ("C:/x", None),
        ("", None),
        ("a\nb", None),
    ] {
        assert_eq!(store::pin(typed).as_deref(), pin, "{typed:?}");
    }
    let draft = Draft {
        next_step: "  look at ReadHeader \n".to_owned(),
        commands: "cargo test a\n\n  cargo test \\\n  b  \n".to_owned(),
        pins: vec!["src/a.rs".into(), "./src/a.rs".into(), "..".into()],
        issue: " https://example.com/1 ".to_owned(),
        ..Draft::default()
    };
    let task = draft.task();
    assert_eq!(task.next_step, "look at ReadHeader");
    assert_eq!(task.commands, ["cargo test a", "cargo test   b"]);
    assert_eq!(task.pins, ["src/a.rs"]);
    assert_eq!(task.issue, "https://example.com/1");
    assert_eq!(Draft::of(&task).task(), task);
}

#[test]
fn renames_are_read_from_name_status_output() {
    let out = "R087\0src/a.rs\0src/b.rs\0M\0x.rs\0C100\0c.rs\0d.rs\0D\0gone.rs\0";
    let found = check::parse_renames(out);
    assert_eq!(found.len(), 1);
    assert_eq!(found.get("src/a.rs").map(String::as_str), Some("src/b.rs"));
}

/// An empty folder of its own for a test, outside any repository.
fn scratch(name: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("gitcraft {name} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
