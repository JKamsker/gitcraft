//! What must not go away with a worktree though `git status` is silent about it, and coming
//! back to a place where things changed meanwhile.

use std::path::{Path, PathBuf};

use super::super::Blocker;
use super::super::archive::Store;
use super::super::tests::{Fixture, write};
use super::{Detached, Outcome, hibernate, list, look, restore};

fn text(e: std::io::Error) -> String {
    e.to_string()
}

fn put_away(f: &Fixture, wt: &Path) -> Result<String, String> {
    let found = look(f.repo.path(), wt, None)?;
    let outcome = hibernate(f.repo.path(), &found, None, 1_700_000_000)?;
    assert_eq!(outcome, Outcome::Hibernated);
    let listed = list(f.repo.path())?;
    let last = listed.first().ok_or("not listed")?;
    Ok(last.record.id.clone())
}

fn blockers(f: &Fixture, wt: &Path) -> Result<Vec<Blocker>, String> {
    look(f.repo.path(), wt, None).map(|look| look.blockers)
}

#[test]
fn a_submodule_keeps_its_worktree_though_git_is_told_to_ignore_it() -> Result<(), String> {
    let f = Fixture::new("hibernate submodule")?;
    let wt = f.open_worktree("topic")?;
    let source = f.repo.path().to_string_lossy().into_owned();
    let add = [
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "--quiet",
        "add",
        &source,
        "sub",
    ];
    f.git(&wt, &add)?;
    f.git(
        &wt,
        &["config", "-f", ".gitmodules", "submodule.sub.ignore", "all"],
    )?;
    f.git(&wt, &["add", ".gitmodules"])?;
    f.git(&wt, &["commit", "-qm", "submodule"])?;
    write(&wt, "sub/base.txt", b"edited\n")?;
    assert_eq!(f.git(&wt, &["status", "--porcelain"])?, "");
    assert_eq!(blockers(&f, &wt)?, [Blocker::Submodules]);

    // One with its repository in its own folder, cloned there by hand.
    f.git(&wt, &["submodule", "--quiet", "deinit", "-f", "sub"])?;
    let private = PathBuf::from(f.git(&wt, &["rev-parse", "--git-dir"])?.trim());
    std::fs::remove_dir_all(private.join("modules")).map_err(text)?;
    assert_eq!(blockers(&f, &wt)?, []);
    f.git(&wt, &["clone", "-q", &source, "sub"])?;
    assert_eq!(blockers(&f, &wt)?, [Blocker::Submodules]);
    Ok(())
}

#[test]
fn edits_git_was_told_not_to_look_for_keep_it() -> Result<(), String> {
    let f = Fixture::new("hibernate unwatched")?;
    let wt = f.open_worktree("topic")?;
    for (on, off) in [
        ("--skip-worktree", "--no-skip-worktree"),
        ("--assume-unchanged", "--no-assume-unchanged"),
    ] {
        f.git(&wt, &["update-index", on, "topic.txt"])?;
        write(&wt, "topic.txt", b"edited\n")?;
        assert_eq!(f.git(&wt, &["status", "--porcelain"])?, "");
        assert_eq!(blockers(&f, &wt)?, [Blocker::Unwatched(1)]);
        f.git(&wt, &["update-index", off, "topic.txt"])?;
        f.git(&wt, &["checkout", "-q", "--", "topic.txt"])?;
    }
    // What a sparse checkout leaves out isn't there to be lost.
    f.git(&wt, &["update-index", "--skip-worktree", "topic.txt"])?;
    std::fs::remove_file(wt.join("topic.txt")).map_err(text)?;
    assert_eq!(blockers(&f, &wt)?, []);
    // A file deleted that git was told not to look at is.
    f.git(&wt, &["update-index", "--no-skip-worktree", "topic.txt"])?;
    f.git(&wt, &["update-index", "--assume-unchanged", "topic.txt"])?;
    assert_eq!(f.git(&wt, &["status", "--porcelain"])?, "");
    assert_eq!(blockers(&f, &wt)?, [Blocker::Unwatched(1)]);
    Ok(())
}

#[test]
fn a_worktree_inside_it_keeps_it() -> Result<(), String> {
    let f = Fixture::new("hibernate nested")?;
    let wt = f.open_worktree("topic")?;
    std::fs::write(f.repo.path().join(".git/info/exclude"), "/.wt/\n").map_err(text)?;
    f.repo.branch("inner", "main")?;
    f.repo.checkout("main")?;
    let inner = wt.join(".wt/inner");
    let folder = inner.to_string_lossy().into_owned();
    f.repo.git(&["worktree", "add", "-q", &folder, "inner"])?;
    let found = blockers(&f, &wt)?;
    assert!(
        matches!(&found[..], [Blocker::HoldsWorktree(at)] if at.ends_with("inner")),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn it_comes_back_beside_another_worktree_of_the_same_folder_name() -> Result<(), String> {
    let f = Fixture::new("hibernate name")?;
    for branch in ["one", "two"] {
        f.repo.branch(branch, "main")?;
    }
    f.repo.checkout("main")?;
    let at = |parent: &str| f.scratch.join(parent).join("login");
    let add = |parent: &str, branch: &str| {
        let folder = at(parent).to_string_lossy().into_owned();
        f.repo.git(&["worktree", "add", "-q", &folder, branch])
    };
    add("a", "one")?;
    write(&at("a"), "ignored", b"")?;
    std::fs::write(f.repo.path().join(".git/info/exclude"), "/ignored\n").map_err(text)?;
    let id = put_away(&f, &at("a"))?;
    // Its parent is gone too, and git gives its name to the next one called alike.
    std::fs::remove_dir(f.scratch.join("a")).map_err(text)?;
    add("b", "two")?;
    // Hibernated, it isn't offered as a plain recovery, which knows no branch or commit.
    assert!(Store::recoveries(f.repo.path())?.is_empty());

    let back = restore(f.repo.path(), &id)?;
    assert!(back.whole && back.detached.is_none(), "{back:?}");
    for (parent, branch) in [("a", "one"), ("b", "two")] {
        let here = f.git(&at(parent), &["branch", "--show-current"])?;
        assert_eq!(here.trim(), branch);
        assert_eq!(f.git(&at(parent), &["status", "--porcelain"])?, "");
    }
    assert!(at("a").join("ignored").is_file());
    f.repo.git(&["worktree", "prune"])?;
    assert_eq!(crate::git::worktrees(f.repo.path(), None)?.len(), 3);
    // And away again, by the name it has now: the other one stays registered.
    put_away(&f, &at("a"))?;
    f.git(&at("b"), &["status", "--porcelain"])?;
    Ok(())
}

#[test]
fn a_missing_worktree_that_has_the_branch_leaves_it_detached() -> Result<(), String> {
    let f = Fixture::new("hibernate missing")?;
    let wt = f.open_worktree("topic")?;
    let tip = f.repo.tip("topic")?;
    let id = put_away(&f, &wt)?;
    super::purge(f.repo.path(), &id, |_| Ok(None))?;
    let other = f.scratch.join("other");
    let folder = other.to_string_lossy().into_owned();
    f.repo.git(&["worktree", "add", "-q", &folder, "topic"])?;
    std::fs::remove_dir_all(&other).map_err(text)?;
    let back = restore(f.repo.path(), &id)?;
    assert!(matches!(back.detached, Some(Detached::Elsewhere(_))));
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?.trim(), tip);
    Ok(())
}
