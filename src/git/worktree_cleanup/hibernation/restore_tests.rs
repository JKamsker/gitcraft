//! What can happen to a retained folder just before it moves back.

use std::path::Path;

use super::super::super::tests::Fixture;
use super::super::lasting_tests::{is_clean_on, put_away, text};
use super::super::list;
use super::*;

#[test]
fn what_deleting_left_is_not_marked_as_whole() -> Result<(), String> {
    let f = Fixture::new("restore purged")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    let state = listed.retained.ok_or("not retained")?.join("git-state");
    let mut record = listed.record.clone();
    (record.purged, record.retained) = (true, None);
    store::write(f.repo.path(), &record)?;
    assert!(mark_whole(f.repo.path(), id, &state).is_err());
    assert!(!state.join(MARK).exists());
    store::write(f.repo.path(), &listed.record)?;
    mark_whole(f.repo.path(), id, &state)?;
    assert!(state.join(MARK).is_file());
    Ok(())
}

#[test]
fn a_folder_that_can_not_move_back_is_kept_with_its_metadata() -> Result<(), String> {
    let f = Fixture::new("restore taken")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let kept = listed.retained.clone().ok_or("not retained")?;
    let taken = |_: &Path| std::fs::write(&wt, "someone else's").map_err(text);
    assert!(Store::restore_marked(f.repo.path(), &kept, taken).is_err());
    assert!(kept.join("git-state/index").is_file() && kept.join("tree/.git").is_file());
    std::fs::remove_file(&wt).map_err(text)?;
    assert_eq!(list(f.repo.path())?, std::slice::from_ref(&listed));
    assert!(restore(f.repo.path(), &listed.record.id)?.whole);
    is_clean_on(&f, &wt, "topic")
}
