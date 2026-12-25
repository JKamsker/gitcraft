//! What has to last while a worktree is hibernated: git tidying up, a repository that is moved, a
//! purge that stops half way, and commits only the worktree knew.

use std::path::{Path, PathBuf};

use super::super::tests::{Fixture, write};
use super::super::unseen::git_dir;
use super::{Listed, Outcome, forget, hibernate, list, look, purge, restore};

pub(super) fn text(e: std::io::Error) -> String {
    e.to_string()
}

pub(super) fn put_away(f: &Fixture, wt: &Path) -> Result<Listed, String> {
    let found = look(f.repo.path(), wt, None)?;
    let outcome = hibernate(f.repo.path(), &found, None, 1_700_000_000)?;
    assert_eq!(outcome, Outcome::Hibernated);
    list(f.repo.path())?.pop().ok_or("not listed".into())
}

pub(super) fn is_clean_on(f: &Fixture, wt: &Path, branch: &str) -> Result<(), String> {
    assert_eq!(f.git(wt, &["branch", "--show-current"])?.trim(), branch);
    assert_eq!(f.git(wt, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn it_comes_back_after_git_removed_the_folder_of_registrations() -> Result<(), String> {
    let f = Fixture::new("hibernate pruned")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    f.repo.git(&["worktree", "prune"])?;
    let registrations = f.repo.path().join(".git/worktrees");
    assert!(!registrations.exists(), "git keeps it now: nothing tested");
    assert!(restore(f.repo.path(), &listed.record.id)?.whole);
    is_clean_on(&f, &wt, "topic")
}

/// The repository's folder, called back by its first name at the end for the fixture.
pub(super) struct Renamed(pub PathBuf, pub PathBuf);

impl Drop for Renamed {
    fn drop(&mut self) {
        let _ = std::fs::rename(&self.1, &self.0);
    }
}

#[test]
fn it_comes_back_to_a_repository_that_was_renamed() -> Result<(), String> {
    let f = Fixture::new("hibernate renamed")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let moved = f.scratch.join("renamed repository");
    std::fs::rename(f.repo.path(), &moved).map_err(text)?;
    let _back = Renamed(f.repo.path().to_owned(), moved.clone());
    assert!(restore(&moved, &listed.record.id)?.whole);
    is_clean_on(&f, &wt, "topic")
}

#[test]
fn a_worktree_with_relative_links_goes_away_and_comes_back() -> Result<(), String> {
    let f = Fixture::new("hibernate relative")?;
    f.repo.branch("topic", "main")?;
    f.repo.checkout("main")?;
    let wt = f.scratch.join("relative");
    let folder = wt.to_string_lossy().into_owned();
    let relative = "worktree.useRelativePaths=true";
    f.repo
        .git(&["-c", relative, "worktree", "add", "-q", &folder, "topic"])?;
    let listed = put_away(&f, &wt)?;
    assert!(restore(f.repo.path(), &listed.record.id)?.whole);
    is_clean_on(&f, &wt, "topic")?;

    // Also with the repository somewhere deeper meanwhile, where the way back is another one.
    f.git(&wt, &["-c", relative, "worktree", "repair"])?;
    let listed = put_away(&f, &wt)?;
    let deeper = f.scratch.join("some/where/else");
    std::fs::create_dir_all(&deeper).map_err(text)?;
    let moved = deeper.join("repository");
    std::fs::rename(f.repo.path(), &moved).map_err(text)?;
    let _back = Renamed(f.repo.path().to_owned(), moved.clone());
    assert!(restore(&moved, &listed.record.id)?.whole);
    f.git(&moved, &["worktree", "prune", "--expire", "now"])?;
    is_clean_on(&f, &wt, "topic")
}

#[test]
fn commits_only_the_worktree_knew_outlast_gits_cleaning() -> Result<(), String> {
    let f = Fixture::new("hibernate own commits")?;
    let wt = f.open_worktree("topic")?;
    let mut own = Vec::new();
    for name in ["one", "two"] {
        f.git(&wt, &["checkout", "-q", "--detach", "topic"])?;
        write(&wt, "own.txt", name.as_bytes())?;
        f.git(&wt, &["add", "own.txt"])?;
        f.git(&wt, &["commit", "-qm", name])?;
        own.push(f.git(&wt, &["rev-parse", "HEAD"])?.trim().to_owned());
    }
    f.git(&wt, &["update-ref", "refs/worktree/mine", &own[1]])?;
    f.git(&wt, &["checkout", "-q", "topic"])?;
    let listed = put_away(&f, &wt)?;
    f.repo
        .git(&["-c", "gc.pruneExpire=now", "gc", "-q", "--prune=now"])?;
    for commit in &own {
        f.repo.git(&["cat-file", "-e", commit])?;
    }
    restore(f.repo.path(), &listed.record.id)?;
    let mine = f.git(&wt, &["rev-parse", "refs/worktree/mine"])?;
    assert_eq!(mine.trim(), own[1]);
    assert_eq!(f.repo.git(&["for-each-ref", "refs/gitcraft"])?, "");
    Ok(())
}

/// The worktree is pinned twice, and what the first time found can be gone from it by the second.
#[test]
fn what_was_kept_before_stays_kept() -> Result<(), String> {
    let f = Fixture::new("hibernate kept twice")?;
    let wt = f.open_worktree("topic")?;
    let head = f.repo.tip("topic")?;
    let mut own = Vec::new();
    for name in ["one", "two"] {
        f.git(&wt, &["checkout", "-q", "--detach", "topic"])?;
        f.git(&wt, &["commit", "-q", "--allow-empty", "-m", name])?;
        own.push(f.git(&wt, &["rev-parse", "HEAD"])?.trim().to_owned());
        f.git(&wt, &["checkout", "-q", "topic"])?;
        super::pin_own(f.repo.path(), &wt, "abc", &head)?;
        std::fs::write(git_dir(&wt)?.join("logs/HEAD"), "").map_err(text)?;
    }
    let kept = || {
        f.repo
            .git(&["rev-parse", "refs/gitcraft/hibernated-own/abc"])
    };
    let before = kept()?;
    super::pin_own(f.repo.path(), &wt, "abc", &head)?;
    assert_eq!(kept()?, before, "nothing new to keep");
    f.repo.git(&["gc", "-q", "--prune=now"])?;
    for commit in &own {
        f.repo.git(&["cat-file", "-e", commit])?;
    }
    Ok(())
}

/// A commit has no tag for a parent: git would delete it, and the ref would lead nowhere.
#[test]
fn a_ref_of_its_own_to_a_tag_keeps_the_worktree_where_it_is() -> Result<(), String> {
    let f = Fixture::new("hibernate own tag")?;
    let wt = f.open_worktree("topic")?;
    f.git(&wt, &["tag", "-a", "-m", "mine", "mine"])?;
    f.git(&wt, &["update-ref", "refs/worktree/mine", "refs/tags/mine"])?;
    f.git(&wt, &["tag", "-d", "mine"])?;
    let found = look(f.repo.path(), &wt, None)?;
    assert!(hibernate(f.repo.path(), &found, None, 1_700_000_000).is_err());
    is_clean_on(&f, &wt, "topic")?;
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(f.repo.git(&["for-each-ref", "refs/gitcraft"])?, "");
    f.git(&wt, &["update-ref", "-d", "refs/worktree/mine"])?;
    put_away(&f, &wt).map(drop)
}

/// The commits of an entry are its own: they stay when another entry with them goes, and one
/// that only the oldest line of the reflog names, as where it came from, is among them.
#[test]
fn commits_two_worktrees_knew_stay_with_the_one_that_is_left() -> Result<(), String> {
    let f = Fixture::new("hibernate shared commits")?;
    let (first, second) = (f.open_worktree("topic")?, f.open_worktree("other")?);
    f.git(&first, &["checkout", "-q", "--detach", "topic"])?;
    write(&first, "own.txt", b"own")?;
    f.git(&first, &["add", "own.txt"])?;
    f.git(&first, &["commit", "-qm", "own"])?;
    let own = f.git(&first, &["rev-parse", "HEAD"])?.trim().to_owned();
    for (wt, branch) in [(&first, "topic"), (&second, "other")] {
        f.git(wt, &["checkout", "-q", "--detach", &own])?;
        let expire = [
            "reflog",
            "expire",
            "--expire=now",
            "--expire-unreachable=now",
        ];
        f.git(wt, &[&expire[..], &["HEAD"]].concat())?;
        f.git(wt, &["checkout", "-q", branch])?;
        assert!(!f.git(wt, &["reflog", "--format=%H"])?.contains(&own));
    }
    let one = put_away(&f, &first)?.record.id;
    let other = put_away(&f, &second)?.record.id;
    let both = [one, other];
    let first = list(f.repo.path())?;
    let first = first.iter().find(|l| l.record.branch == "topic");
    let first = first.ok_or("not listed")?.record.id.clone();
    assert!(both.contains(&first));
    purge(f.repo.path(), &first, |_| Ok(None))?;
    forget(f.repo.path(), &first)?;
    f.repo
        .git(&["-c", "gc.pruneExpire=now", "gc", "-q", "--prune=now"])?;
    f.repo.git(&["cat-file", "-e", &own])?;
    Ok(())
}

/// There git has no file for the reflog, which alone names the commit before an amend here.
#[test]
fn commits_only_a_reftables_reflog_names_stay() -> Result<(), String> {
    let f = Fixture::new("hibernate reftable")?;
    let migrate = ["refs", "migrate", "--ref-format=reftable"];
    if f.repo.git(&migrate).is_err() {
        assert!(std::env::var_os("CI").is_none(), "CI's git has reftables");
        eprintln!("this git can't migrate to a reftable: not checked");
        return Ok(());
    }
    let wt = f.open_worktree("topic")?;
    f.git(&wt, &["checkout", "-q", "--detach"])?;
    f.git(&wt, &["commit", "-q", "--allow-empty", "-m", "own"])?;
    let own = f.git(&wt, &["rev-parse", "HEAD"])?.trim().to_owned();
    let all = ["--expire=now", "--expire-unreachable=now", "HEAD"];
    f.git(&wt, &[&["reflog", "expire"], &all[..]].concat())?;
    f.git(
        &wt,
        &["commit", "-q", "--amend", "--allow-empty", "-m", "b"],
    )?;
    f.git(&wt, &["checkout", "-q", "topic"])?;
    assert!(!f.git(&wt, &["reflog", "--format=%H"])?.contains(&own));
    put_away(&f, &wt)?;
    f.repo.git(&["gc", "-q", "--prune=now"])?;
    f.repo.git(&["cat-file", "-e", &own]).map(drop)
}

#[test]
fn repositories_in_ignored_folders_are_named() -> Result<(), String> {
    let f = Fixture::new("hibernate ignored repository")?;
    let wt = f.open_worktree("topic")?;
    let exclude = f.repo.path().join(".git/info/exclude");
    std::fs::write(exclude, "/vendor/\n").map_err(text)?;
    write(&wt, "vendor/notes.txt", b"notes\n")?;
    let inner = wt.join("vendor/deep/lib");
    std::fs::create_dir_all(&inner).map_err(text)?;
    f.git(&inner, &["init", "-q"])?;
    f.git(&wt, &["init", "-q", "--bare", "vendor/cache.git"])?;
    let listed = put_away(&f, &wt)?;
    let named = ["vendor/cache.git", "vendor/deep/lib"];
    assert_eq!(listed.record.repositories, named);
    Ok(())
}

/// An ignored folder that nothing can be deleted from, as Go's module cache has them.
#[cfg(unix)]
#[test]
fn a_purge_that_stops_half_way_leaves_a_worktree_to_check_out_again() -> Result<(), String> {
    use super::super::archive::Store;
    use std::os::unix::fs::PermissionsExt;
    if rustix::process::geteuid().is_root() {
        return Ok(());
    }
    let f = Fixture::new("hibernate half purged")?;
    let wt = f.open_worktree("topic")?;
    let exclude = f.repo.path().join(".git/info/exclude");
    std::fs::write(exclude, "/cache/\n").map_err(text)?;
    write(&wt, "cache/module.go", b"package x\n")?;
    let mode = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(text)
    };
    mode(&wt.join("cache"), 0o555)?;
    let listed = put_away(&f, &wt)?;
    let kept = listed.retained.clone().ok_or("not retained")?;
    let id = &listed.record.id;
    assert!(purge(f.repo.path(), id, |_| Ok(None)).is_err());
    let now = list(f.repo.path())?.pop().ok_or("not listed")?;
    assert_eq!(now.retained, None);
    let left = Store::recoveries(f.repo.path())?;
    assert_eq!(left.len(), 1, "what is left can still be purged");
    assert!(!restore(f.repo.path(), id)?.whole);
    is_clean_on(&f, &wt, "topic")?;
    mode(&kept.join("tree/cache"), 0o755)?;
    Store::purge_recovery(f.repo.path(), &kept, |_| Ok(None))
}

#[test]
fn a_purge_that_is_refused_changes_nothing() -> Result<(), String> {
    let f = Fixture::new("hibernate purge refused")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    let used = |_: &Path| Ok(Some("a terminal".to_owned()));
    assert!(purge(f.repo.path(), id, used).is_err());
    assert_eq!(list(f.repo.path())?, std::slice::from_ref(&listed));
    assert!(forget(f.repo.path(), id).is_err());
    purge(f.repo.path(), id, |_| Ok(None))?;
    assert!(purge(f.repo.path(), id, |_| Ok(None)).is_err());
    forget(f.repo.path(), id)
}
