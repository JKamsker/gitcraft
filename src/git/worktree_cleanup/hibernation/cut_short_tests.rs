//! Hibernating, restoring and forgetting that is cut short, or done twice at once: nothing is
//! lost, and it can be asked for again.

use std::path::{Path, PathBuf};

use super::super::archive::Store;
use super::super::recovery::{plain_dir, root};
use super::super::tests::{Fixture, write};
use super::lasting_tests::{Renamed, is_clean_on, put_away, text};
use super::{Listed, Outcome, Record, forget, hibernate, list, look, purge, restore, store};

/// `record` as it is before its folder is noted in it.
fn unnoted(f: &Fixture, record: &Record) -> Result<(), String> {
    let mut early = record.clone();
    early.retained = None;
    store::write(f.repo.path(), &early)
}

#[test]
fn a_folder_put_away_but_not_noted_yet_comes_back_whole() -> Result<(), String> {
    let f = Fixture::new("hibernate unnoted")?;
    let wt = f.open_worktree("topic")?;
    let exclude = f.repo.path().join(".git/info/exclude");
    std::fs::write(exclude, "/.env\n").map_err(text)?;
    write(&wt, ".env", b"SECRET=1\n")?;
    let listed = put_away(&f, &wt)?;
    unnoted(&f, &listed.record)?;
    assert_eq!(list(f.repo.path())?, std::slice::from_ref(&listed));
    let others = Store::recoveries(f.repo.path())?;
    assert_eq!(others, [], "it is offered once");
    let id = &listed.record.id;
    assert!(forget(f.repo.path(), id).is_err());
    assert!(restore(f.repo.path(), id)?.whole);
    assert!(wt.join(".env").is_file());
    is_clean_on(&f, &wt, "topic")?;

    // Once it is deleted on purpose, it is no longer looked for.
    let listed = put_away(&f, &wt)?;
    unnoted(&f, &listed.record)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    assert!(!restore(f.repo.path(), id)?.whole);
    is_clean_on(&f, &wt, "topic")
}

/// Stopped before git's metadata was put away with the folder, and the repository renamed since.
#[test]
fn a_folder_git_still_has_registered_comes_back_too() -> Result<(), String> {
    let f = Fixture::new("hibernate registered")?;
    let wt = f.open_worktree("topic")?;
    comes_back_registered(&f, &wt)
}

/// Git knows the worktree by another path than the one it was put away by.
#[cfg(unix)]
#[test]
fn a_registered_folder_reached_through_a_link_comes_back_too() -> Result<(), String> {
    let f = Fixture::new("hibernate linked")?;
    let wt = f.open_worktree("topic")?;
    comes_back_registered(&f, &through_a_link(&f, &wt)?)
}

/// The path of `wt` through a link to the folder it is in.
#[cfg(unix)]
fn through_a_link(f: &Fixture, wt: &Path) -> Result<PathBuf, String> {
    let folder = wt.parent().ok_or("no parent")?;
    let alias = f.scratch.join("alias");
    std::os::unix::fs::symlink(folder, &alias).map_err(text)?;
    Ok(alias.join(wt.file_name().ok_or("no name")?))
}

/// Puts git's metadata of `listed` back where it was before it was put away, and says where.
fn registered_again(f: &Fixture, listed: &Listed) -> Result<PathBuf, String> {
    let kept = listed.retained.as_ref().ok_or("not retained")?;
    let link = std::fs::read_to_string(kept.join("tree/.git")).map_err(text)?;
    let admin = PathBuf::from(link.trim_end().trim_start_matches("gitdir: "));
    let registrations = f.repo.path().join(".git/worktrees");
    std::fs::create_dir_all(registrations).map_err(text)?;
    std::fs::rename(kept.join("git-state"), &admin).map_err(text)?;
    Ok(admin)
}

#[test]
fn a_registered_folder_that_can_not_be_marked_stays_put_away() -> Result<(), String> {
    let f = Fixture::new("hibernate registered unmarked")?;
    let wt = f.open_worktree("topic")?;
    stays_put_away(&f, &wt)
}

/// While the folder is away, git's path for it and the record's are still of the same place.
#[cfg(unix)]
#[test]
fn a_registered_folder_reached_through_a_link_is_not_elsewhere() -> Result<(), String> {
    let f = Fixture::new("hibernate linked unmarked")?;
    let wt = f.open_worktree("topic")?;
    stays_put_away(&f, &through_a_link(&f, &wt)?)
}

fn stays_put_away(f: &Fixture, wt: &Path) -> Result<(), String> {
    let listed = put_away(f, wt)?;
    unnoted(f, &listed.record)?;
    let mark = registered_again(f, &listed)?.join("gitcraft-hibernated");
    std::fs::create_dir(&mark).map_err(text)?;
    let id = &listed.record.id;
    assert!(restore(f.repo.path(), id).is_err());
    assert!(!wt.exists());
    assert_eq!(list(f.repo.path())?, std::slice::from_ref(&listed));
    std::fs::remove_dir(&mark).map_err(text)?;
    assert!(restore(f.repo.path(), id)?.whole);
    is_clean_on(f, wt, "topic")
}

fn comes_back_registered(f: &Fixture, wt: &Path) -> Result<(), String> {
    let listed = put_away(f, wt)?;
    unnoted(f, &listed.record)?;
    registered_again(f, &listed)?;
    let moved = f.scratch.join("renamed repository");
    std::fs::rename(f.repo.path(), &moved).map_err(text)?;
    let _back = Renamed(f.repo.path().to_owned(), moved.clone());
    let back = restore(&moved, &listed.record.id)?;
    assert!(back.whole && back.detached.is_none(), "{back:?}");
    is_clean_on(f, wt, "topic")
}

#[test]
fn a_second_attempt_leaves_the_first_ones_record() -> Result<(), String> {
    let f = Fixture::new("hibernate twice")?;
    let wt = f.open_worktree("topic")?;
    let seen = [
        look(f.repo.path(), &wt, None)?,
        look(f.repo.path(), &wt, None)?,
    ];
    let now = 1_700_000_000;
    let outcome = hibernate(f.repo.path(), &seen[0], None, now)?;
    assert_eq!(outcome, Outcome::Hibernated);
    let listed = list(f.repo.path())?;
    let again = hibernate(f.repo.path(), &seen[1], None, now);
    assert!(again.is_err(), "{again:?}");
    assert_eq!(list(f.repo.path())?, listed);
    let id = &listed.first().ok_or("not listed")?.record.id;
    assert!(restore(f.repo.path(), id)?.whole);
    assert_eq!(f.repo.git(&["for-each-ref", "refs/gitcraft"])?, "");
    Ok(())
}

#[test]
fn it_is_not_forgotten_before_its_refs_are_gone() -> Result<(), String> {
    let f = Fixture::new("hibernate forget")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    let lock = format!(".git/refs/gitcraft/hibernated/{id}.lock");
    let lock = f.repo.path().join(lock);
    std::fs::write(&lock, "").map_err(text)?;
    assert!(forget(f.repo.path(), id).is_err());
    assert_eq!(list(f.repo.path())?.len(), 1);
    std::fs::remove_file(&lock).map_err(text)?;
    forget(f.repo.path(), id)?;
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(f.repo.git(&["for-each-ref", "refs/gitcraft"])?, "");
    Ok(())
}

#[test]
fn a_record_that_could_not_be_read_again_is_not_written() -> Result<(), String> {
    let f = Fixture::new("hibernate long")?;
    let wt = f.open_worktree("topic")?;
    let record = put_away(&f, &wt)?.record;
    let mut long = record.clone();
    long.repositories = vec!["n".repeat(3500); 20];
    assert!(store::write(f.repo.path(), &long).is_err());
    assert_eq!(store::read(f.repo.path(), &record.id)?, record);
    let name = record.retained.as_deref().ok_or("not retained")?;
    assert!(plain_dir(&root(f.repo.path())?.join(name)));
    Ok(())
}
