//! What an undo or a jump never takes along: files git ignores, which it puts a commit's own over
//! without a word, and what was staged since.
use super::*;
use crate::git::stack::test_repo::TestRepo;
use crate::repo::dialogs::branch::create_branch_undo;

/// `settings ü.ini` was tracked in the first commit (returned), and is ignored from the second on.
fn world(name: &str) -> Result<(TestRepo, String), String> {
    let repo = TestRepo::new(&format!("ignored reset {name}"))?;
    let tracked = repo.commit("settings ü.ini", "theirs\n", "settings")?;
    repo.git(&["rm", "-q", "settings ü.ini"])?;
    repo.commit(".gitignore", "settings*\n", "ignore the settings")?;
    Ok((repo, tracked))
}

fn write(repo: &Path, text: &str) -> Result<(), String> {
    std::fs::write(repo.join("settings ü.ini"), text).map_err(|e| e.to_string())
}

fn read(repo: &Path) -> String {
    std::fs::read_to_string(repo.join("settings ü.ini")).unwrap_or_default()
}

fn run(repo: &Path, plan: OperationPlan) -> Result<String, String> {
    run_steps(repo, &plan.encode(), OpKind::plain(), None).0
}

fn reset(args: &[&str], to: &str) -> OperationPlan {
    OperationPlan::default().git(&[args, &[to]].concat())
}

#[test]
fn an_undo_by_reset_refuses_to_replace_an_ignored_file() -> Result<(), String> {
    let (repo, tracked) = world("refuses")?;
    let head = repo.tip("HEAD")?;
    write(repo.path(), "mine\n")?;
    for args in [&["reset", "--keep"][..], &["reset", "-q", "--keep"]] {
        let refused = run(repo.path(), reset(args, &tracked));
        assert!(
            refused
                .as_ref()
                .is_err_and(|e| e.contains("settings ü.ini")),
            "{refused:?}"
        );
        assert_eq!(read(repo.path()), "mine\n");
        assert_eq!(repo.tip("HEAD")?, head);
    }
    // The same as the commit's, nothing is lost; nor is anything when it isn't there.
    write(repo.path(), "theirs\n")?;
    run(repo.path(), reset(&["reset", "--keep"], &tracked))?;
    assert_eq!(repo.tip("HEAD")?, tracked);
    run(repo.path(), reset(&["reset", "--keep"], &head))?;
    assert!(!repo.path().join("settings ü.ini").exists());
    run(repo.path(), reset(&["reset", "--keep"], &tracked))?;
    assert_eq!(read(repo.path()), "theirs\n");
    Ok(())
}

/// A file ignored elsewhere in the tree is in nobody's way.
#[test]
fn ignored_files_out_of_the_way_hold_no_undo_back() -> Result<(), String> {
    let (repo, tracked) = world("elsewhere")?;
    std::fs::write(repo.path().join("settings-other"), "mine").map_err(|e| e.to_string())?;
    run(repo.path(), reset(&["reset", "--keep"], &tracked))?;
    assert!(repo.path().join("settings-other").is_file());
    Ok(())
}

/// Undoing a restack resets the worktrees its branches are checked out in.
#[test]
fn a_reset_in_another_worktree_looks_there() -> Result<(), String> {
    let (repo, tracked) = world("worktree")?;
    let there = tempfile::tempdir().map_err(|e| e.to_string())?;
    let there = there.path().join("wt");
    let folder = there.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-q", "-b", "side", &folder])?;
    write(&there, "mine\n")?;
    let plan = || reset(&["-C", &folder, "reset", "-q", "--keep"], &tracked);
    assert!(run(repo.path(), plan()).is_err());
    assert_eq!(read(&there), "mine\n");
    std::fs::remove_file(there.join("settings ü.ini")).map_err(|e| e.to_string())?;
    run(repo.path(), plan())?;
    assert_eq!(read(&there), "theirs\n");
    Ok(())
}

/// Undoing the creation of a branch checks the one before out again.
#[test]
fn undoing_a_new_branch_keeps_an_ignored_file() -> Result<(), String> {
    let (repo, tracked) = world("branch")?;
    let head = repo.tip("HEAD")?;
    repo.git(&["branch", "old", &tracked])?;
    repo.branch("new", "main")?;
    write(repo.path(), "mine\n")?;
    let undo = create_branch_undo("new", &head, true, "old");
    let refused = run_steps(repo.path(), &undo, OpKind::plain(), None).0;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(read(repo.path()), "mine\n");
    assert_eq!(repo.tip("new")?, head);
    Ok(())
}

/// An ignored file where the commit has a folder, an ignored folder where it has a file, and
/// one in a folder that is ignored as a whole.
#[test]
fn a_file_and_a_folder_of_the_same_name_are_in_each_others_way() -> Result<(), String> {
    for (tracked, mine) in [
        ("cache/a.txt", "cache"),
        ("cache", "cache/a.txt"),
        ("cache/deep/a.txt", "cache/deep"),
        ("cache/a.txt", "cache/a.txt"),
    ] {
        let repo = TestRepo::new("ignored reset folder")?;
        let old = repo.commit(tracked, "theirs\n", "tracked")?;
        repo.git(&["rm", "-q", "-r", "cache"])?;
        let head = repo.commit(".gitignore", "cache\n", "ignored")?;
        let file = repo.path().join(mine);
        file.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, "mine\n"))
            .map_err(|e| e.to_string())?;
        let refused = run(repo.path(), reset(&["reset", "--keep"], &old));
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(refused.is_err(), "{mine} for {tracked}: {refused:?}");
        assert_eq!(kept, "mine\n");
        assert_eq!(repo.tip("HEAD")?, head);
    }
    Ok(())
}

/// Where the file system doesn't tell case apart, neither does what is in the way.
#[test]
fn a_name_in_another_case_is_in_the_way_where_case_does_not_count() -> Result<(), String> {
    let (repo, tracked) = world("case")?;
    repo.git(&["config", "core.ignorecase", "true"])?;
    std::fs::write(repo.path().join("Settings ü.INI"), "mine\n").map_err(|e| e.to_string())?;
    assert!(run(repo.path(), reset(&["reset", "--keep"], &tracked)).is_err());
    Ok(())
}

/// Refused at its last step, an undo would leave the branches before it moved.
#[test]
fn a_reset_that_will_be_refused_stops_the_steps_before_it() -> Result<(), String> {
    let (repo, tracked) = world("ahead")?;
    write(repo.path(), "mine\n")?;
    let plan = OperationPlan::default()
        .git(&["branch", "moved", &tracked])
        .git(&["reset", "--keep", &tracked]);
    assert!(run(repo.path(), plan).is_err());
    assert!(repo.tip("moved").is_err());
    Ok(())
}

/// Git leaves the folder of a submodule that comes back as it is.
#[test]
fn a_submodule_does_not_take_what_is_in_its_folder() -> Result<(), String> {
    let repo = TestRepo::new("ignored reset submodule")?;
    let base = repo.commit("a.txt", "a\n", "base")?;
    let link = format!("160000,{base},lib");
    repo.git(&["update-index", "--add", "--cacheinfo", &link])?;
    repo.git(&["commit", "-q", "-m", "submodule"])?;
    let old = repo.tip("HEAD")?;
    repo.git(&["rm", "-q", "--cached", "lib"])?;
    repo.commit(".gitignore", "lib/\n", "ignored")?;
    let file = repo.path().join("lib/mine.txt");
    std::fs::create_dir_all(repo.path().join("lib"))
        .and_then(|()| std::fs::write(&file, "mine\n"))
        .map_err(|e| e.to_string())?;
    run(repo.path(), reset(&["reset", "--keep"], &old))?;
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    assert_eq!(kept, "mine\n");
    Ok(())
}

/// A checkout that is refused itself says so in git's words, which the dialog for files in the
/// way reads.
#[test]
fn a_checkout_in_the_way_is_refused_by_git_itself() -> Result<(), String> {
    let (repo, tracked) = world("dialog")?;
    repo.git(&["branch", "old", &tracked])?;
    write(repo.path(), "mine\n")?;
    let plan = OperationPlan::default()
        .git(&["checkout", "--no-overwrite-ignore", "old", "--"])
        .git(&["reset", "--keep", &tracked]);
    let refused = run(repo.path(), plan).err().unwrap_or_default();
    assert!(
        refused.contains("would be overwritten by checkout"),
        "{refused}"
    );
    assert_eq!(read(repo.path()), "mine\n");
    Ok(())
}
