//! Hibernating worktrees of real repositories and bringing them back: whole, after a purge,
//! and when the branch moved, went or was checked out elsewhere meanwhile.

use std::path::Path;

use super::super::Blocker;
use super::super::archive::Store;
use super::super::tests::{Fixture, UNICODE, write};
use super::{Back, Detached, Listed, Outcome, forget, hibernate, list, look, restore};

const NOW: i64 = 1_700_000_000;

fn put_away(f: &Fixture, wt: &Path) -> Result<Outcome, String> {
    let found = look(f.repo.path(), wt, None)?;
    hibernate(f.repo.path(), &found, None, NOW)
}

/// The one hibernated worktree.
fn only(f: &Fixture) -> Result<Listed, String> {
    let mut all = list(f.repo.path())?;
    match (all.pop(), all.is_empty()) {
        (Some(one), true) => Ok(one),
        other => Err(format!("not one: {other:?}")),
    }
}

fn purge(f: &Fixture) -> Result<(), String> {
    super::purge(f.repo.path(), &only(f)?.record.id, |_| Ok(None))
}

fn refs(f: &Fixture) -> Result<String, String> {
    f.repo.git(&["for-each-ref", "refs/gitcraft"])
}

#[test]
fn an_unmerged_clean_worktree_goes_away_and_comes_back_whole() -> Result<(), String> {
    let f = Fixture::new("hibernate whole")?;
    let wt = f.open_worktree("topic")?;
    write(&wt, ".git-ignored", b"")?;
    let exclude = f.repo.path().join(".git/info/exclude");
    std::fs::write(exclude, "/.git-ignored\n/.env\n").map_err(|e| e.to_string())?;
    write(&wt, ".env", b"SECRET=1\n")?;
    let tip = f.repo.tip("topic")?;
    assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
    assert!(!wt.exists());
    assert_eq!(f.repo.tip("topic")?, tip, "the branch stays");
    assert!(refs(&f)?.contains(&tip));
    let listed = only(&f)?;
    assert_eq!(
        (listed.record.branch.as_str(), &listed.record.head),
        ("topic", &tip)
    );
    assert_eq!((listed.record.ignored, listed.record.ignored_bytes), (2, 9));
    assert!(listed.retained.is_some() && !listed.occupied && listed.detached.is_none());

    let back = restore(f.repo.path(), &listed.record.id)?;
    assert_eq!(
        back,
        Back {
            whole: true,
            detached: None,
            complaint: None
        }
    );
    assert_eq!(f.git(&wt, &["branch", "--show-current"])?.trim(), "topic");
    assert_eq!(f.git(&wt, &["status", "--porcelain"])?, "");
    assert!(wt.join(".env").is_file());
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(refs(&f)?, "");
    Ok(())
}

#[test]
fn work_that_git_does_not_have_is_never_put_away() -> Result<(), String> {
    let f = Fixture::new("hibernate kept")?;
    let wt = f.open_worktree("topic")?;
    write(&wt, "topic.txt", b"edited\n")?;
    assert_eq!(
        look(f.repo.path(), &wt, None)?.blockers,
        [Blocker::Changed(1)]
    );
    f.git(&wt, &["checkout", "-q", "--", "."])?;
    write(&wt, UNICODE, b"new\n")?;
    assert_eq!(
        put_away(&f, &wt)?,
        Outcome::Kept(vec![Blocker::Untracked(1)])
    );
    std::fs::remove_file(wt.join(UNICODE)).map_err(|e| e.to_string())?;
    // Written after it was looked at.
    let found = look(f.repo.path(), &wt, None)?;
    write(&wt, "later.txt", b"later\n")?;
    assert_eq!(
        hibernate(f.repo.path(), &found, None, NOW)?,
        Outcome::Changed
    );
    std::fs::remove_file(wt.join("later.txt")).map_err(|e| e.to_string())?;
    let in_use = Some("a terminal".to_owned());
    assert_eq!(
        hibernate(f.repo.path(), &found, in_use, NOW)?,
        Outcome::Kept(vec![Blocker::InUse("a terminal".into())])
    );
    f.git(&wt, &["checkout", "-q", "--detach"])?;
    assert_eq!(
        look(f.repo.path(), &wt, None)?.blockers,
        [Blocker::Detached]
    );
    let main = look(f.repo.path(), f.repo.path(), None)?.blockers;
    assert!(main.contains(&Blocker::Primary), "{main:?}");
    assert!(wt.join("topic.txt").is_file());
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(refs(&f)?, "", "no ref is left behind");
    Ok(())
}

#[test]
fn once_purged_it_is_checked_out_again() -> Result<(), String> {
    let f = Fixture::new("hibernate purged")?;
    let wt = f.open_worktree("topic")?;
    assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
    purge(&f)?;
    let listed = only(&f)?;
    assert_eq!(listed.retained, None);
    let back = restore(f.repo.path(), &listed.record.id)?;
    assert_eq!(
        back,
        Back {
            whole: false,
            detached: None,
            complaint: None
        }
    );
    assert_eq!(f.git(&wt, &["branch", "--show-current"])?.trim(), "topic");
    assert!(wt.join("topic.txt").is_file());
    assert_eq!(list(f.repo.path())?, []);
    Ok(())
}

#[test]
fn a_branch_that_moved_or_is_elsewhere_leaves_it_detached_at_its_commit() -> Result<(), String> {
    for purged in [false, true] {
        let f = Fixture::new(&format!("hibernate moved {purged}"))?;
        let wt = f.open_worktree("topic")?;
        let tip = f.repo.tip("topic")?;
        assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
        if purged {
            purge(&f)?;
        }
        f.repo.checkout("topic")?;
        assert!(matches!(only(&f)?.detached, Some(Detached::Elsewhere(_))));
        let moved = f.repo.commit("more.txt", "more\n", "more")?;
        let listed = only(&f)?;
        assert_eq!(listed.detached, Some(Detached::Moved(moved.clone())));
        let back = restore(f.repo.path(), &listed.record.id)?;
        assert_eq!(back.detached, Some(Detached::Moved(moved.clone())));
        assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?.trim(), tip);
        assert_eq!(f.git(&wt, &["branch", "--show-current"])?, "");
        assert_eq!(f.git(&wt, &["status", "--porcelain"])?, "");
        assert_eq!(f.repo.tip("topic")?, moved, "the branch is not touched");
    }
    Ok(())
}

#[test]
fn a_deleted_branch_does_not_lose_the_commit() -> Result<(), String> {
    let f = Fixture::new("hibernate gone")?;
    let wt = f.open_worktree("topic")?;
    let tip = f.repo.tip("topic")?;
    assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
    purge(&f)?;
    f.repo.git(&["branch", "-q", "-D", "topic"])?;
    f.repo.git(&["reflog", "expire", "--expire=now", "--all"])?;
    f.repo.git(&["gc", "-q", "--prune=now"])?;
    let listed = only(&f)?;
    assert_eq!(listed.detached, Some(Detached::Gone));
    restore(f.repo.path(), &listed.record.id)?;
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?.trim(), tip);
    Ok(())
}

#[test]
fn an_occupied_place_keeps_it_and_it_is_forgotten_only_without_its_folder() -> Result<(), String> {
    let f = Fixture::new("hibernate occupied")?;
    let wt = f.open_worktree("topic")?;
    assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
    write(&wt, "someone.txt", b"else's\n")?;
    let listed = only(&f)?;
    assert!(listed.occupied);
    assert!(restore(f.repo.path(), &listed.record.id).is_err());
    assert_eq!(only(&f)?, listed);
    assert!(wt.join("someone.txt").is_file());
    // Without its record nothing would say which commit the folder is of.
    assert!(forget(f.repo.path(), &listed.record.id).is_err());
    assert_eq!(only(&f)?, listed);
    purge(&f)?;
    forget(f.repo.path(), &listed.record.id)?;
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(refs(&f)?, "");
    assert_eq!(Store::recoveries(f.repo.path())?, []);
    Ok(())
}

#[test]
fn records_that_are_damaged_foreign_or_newer_are_not_used() -> Result<(), String> {
    let f = Fixture::new("hibernate records")?;
    let wt = f.open_worktree("topic")?;
    assert_eq!(put_away(&f, &wt)?, Outcome::Hibernated);
    let id = only(&f)?.record.id;
    let folder = f.repo.path().join(".git/gitcraft/hibernated");
    let file = folder.join(format!("{id}.json"));
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let retained = text.replace("\"tree-", "\"../tree-");
    assert_ne!(retained, text);
    for bad in [
        text.replace("\"version\": 1", "\"version\": 2"),
        text[..text.len() / 2].to_owned(),
        retained,
    ] {
        std::fs::write(&file, bad).map_err(|e| e.to_string())?;
        assert_eq!(list(f.repo.path())?, []);
        assert!(restore(f.repo.path(), &id).is_err());
    }
    std::fs::write(folder.join("ab.json"), &text).map_err(|e| e.to_string())?;
    assert_eq!(list(f.repo.path())?, [], "a copy under another name");
    assert!(restore(f.repo.path(), "../../config").is_err());
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    assert_eq!(only(&f)?.record.id, id);
    Ok(())
}
