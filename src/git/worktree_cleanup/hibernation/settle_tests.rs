//! A branch that moves, or a hook that fails, while a worktree is on its way back.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::super::tests::Fixture;
use super::lasting_tests::{is_clean_on, put_away, text};
use super::{Detached, Listed, list, purge, restore};

/// The hook `name`; `post-checkout` runs while the commit is checked out.
fn hook(f: &Fixture, name: &str, script: &str) -> Result<(), String> {
    let hooks = f.repo.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).map_err(text)?;
    let hook = hooks.join(name);
    std::fs::write(&hook, script).map_err(text)?;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).map_err(text)
}

#[test]
fn a_branch_that_moves_meanwhile_leaves_it_at_its_commit() -> Result<(), String> {
    let f = Fixture::new("settle moved")?;
    let wt = f.open_worktree("topic")?;
    let (tip, main) = (f.repo.tip("topic")?, f.repo.tip("main")?);
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    assert_eq!(list(f.repo.path())?[0].detached, None);
    hook(
        &f,
        "post-checkout",
        "#!/bin/sh\ngit update-ref refs/heads/topic main\n",
    )?;
    let back = restore(f.repo.path(), id)?;
    assert_eq!(back.detached, Some(Detached::Moved(main)));
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?.trim(), tip);
    is_clean_on(&f, &wt, "")
}

#[test]
fn a_hook_that_fails_is_said_and_it_is_back_on_its_branch() -> Result<(), String> {
    let f = Fixture::new("settle hook")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    hook(
        &f,
        "post-checkout",
        "#!/bin/sh\necho 'git-lfs was not found' >&2\nexit 2\n",
    )?;
    let back = restore(f.repo.path(), id)?;
    let complaint = back.complaint.ok_or("not said")?;
    assert!(complaint.contains("git-lfs"), "{complaint}");
    assert_eq!(back.detached, None);
    assert_eq!(list(f.repo.path())?, []);
    is_clean_on(&f, &wt, "topic")
}

/// Git's hook for changed refs stands in for someone who checks the branch out after it was
/// found free, just before the worktree is put on it.
#[test]
fn a_branch_checked_out_meanwhile_stays_with_the_other_worktree() -> Result<(), String> {
    let f = Fixture::new("settle taken")?;
    let wt = f.open_worktree("topic")?;
    let tip = f.repo.tip("topic")?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    let other = wt.with_file_name("taken meanwhile");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = prepared ] && grep -q 'ref:refs/heads/topic HEAD' || exit 0\n\
         [ -e '{0}' ] && exit 0\nunset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE\n\
         cd '{1}' && git worktree add -q '{0}' topic >&2\n",
        other.display(),
        f.repo.path().display(),
    );
    hook(&f, "reference-transaction", &script)?;
    let back = restore(f.repo.path(), id)?;
    // A git older than 2.46 doesn't tell the hook of `HEAD` being put on a branch.
    if !other.exists() {
        return Ok(());
    }
    assert!(matches!(back.detached, Some(Detached::Elsewhere(_))));
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?.trim(), tip);
    is_clean_on(&f, &wt, "")?;
    is_clean_on(&f, &other, "topic")
}

/// The worktree is back, but its `HEAD` can't be put right: something holds the lock.
fn stopped_half_way(f: &Fixture, wt: &Path) -> Result<Listed, String> {
    let listed = put_away(f, wt)?;
    f.repo.git(&["update-ref", "refs/heads/topic", "main"])?;
    let kept = listed.retained.as_ref().ok_or("not retained")?;
    std::fs::write(kept.join("git-state/HEAD.lock"), "").map_err(text)?;
    assert!(restore(f.repo.path(), &listed.record.id).is_err());
    let now = list(f.repo.path())?.pop().ok_or("not listed any more")?;
    assert!(now.returned && !now.occupied, "{now:?}");
    let git_dir = f.git(wt, &["rev-parse", "--absolute-git-dir"])?;
    std::fs::remove_file(Path::new(git_dir.trim()).join("HEAD.lock")).map_err(text)?;
    Ok(now)
}

#[test]
fn a_restore_that_stopped_is_finished_when_asked_again() -> Result<(), String> {
    let f = Fixture::new("settle again")?;
    let wt = f.open_worktree("topic")?;
    let listed = stopped_half_way(&f, &wt)?;
    let back = restore(f.repo.path(), &listed.record.id)?;
    assert!(back.whole);
    let main = f.repo.tip("main")?;
    assert_eq!(back.detached, Some(Detached::Moved(main)));
    let head = f.git(&wt, &["rev-parse", "HEAD"])?;
    assert_eq!(head.trim(), listed.record.head);
    is_clean_on(&f, &wt, "")?;
    assert_eq!(list(f.repo.path())?, []);
    assert_eq!(f.repo.git(&["for-each-ref", "refs/gitcraft"])?, "");
    Ok(())
}

#[test]
fn what_was_done_there_since_a_restore_stopped_stays() -> Result<(), String> {
    let f = Fixture::new("settle worked")?;
    let wt = f.open_worktree("topic")?;
    let listed = stopped_half_way(&f, &wt)?;
    f.git(&wt, &["reset", "-q", "--hard"])?;
    f.git(&wt, &["commit", "-q", "--allow-empty", "-m", "since"])?;
    let since = f.git(&wt, &["rev-parse", "HEAD"])?;
    restore(f.repo.path(), &listed.record.id)?;
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?, since);
    is_clean_on(&f, &wt, "topic")?;
    assert_eq!(list(f.repo.path())?, []);
    Ok(())
}

/// Its files were recorded, and the branch had moved: committed there, nothing is left to put
/// right.
#[test]
fn what_came_back_and_was_committed_stays_on_its_branch() -> Result<(), String> {
    let f = Fixture::new("settle committed")?;
    let wt = f.open_worktree("topic")?;
    let listed = stopped_half_way(&f, &wt)?;
    f.git(&wt, &["commit", "-q", "-m", "the files that came back"])?;
    let since = f.git(&wt, &["rev-parse", "HEAD"])?;
    assert_eq!(restore(f.repo.path(), &listed.record.id)?.detached, None);
    assert_eq!(f.git(&wt, &["rev-parse", "HEAD"])?, since);
    is_clean_on(&f, &wt, "topic")
}

#[test]
fn a_hook_that_checks_out_something_else_is_said() -> Result<(), String> {
    let f = Fixture::new("settle hook elsewhere")?;
    let wt = f.open_worktree("topic")?;
    f.repo.git(&["branch", "elsewhere", "main"])?;
    let listed = put_away(&f, &wt)?;
    let id = &listed.record.id;
    purge(f.repo.path(), id, |_| Ok(None))?;
    hook(
        &f,
        "post-checkout",
        "#!/bin/sh\n[ \"$(git rev-parse HEAD)\" = \"$(git rev-parse elsewhere)\" ] || \
         git checkout -q elsewhere\n",
    )?;
    assert!(restore(f.repo.path(), id).is_err());
    is_clean_on(&f, &wt, "elsewhere")?;
    assert!(list(f.repo.path())?[0].returned);
    // Asked again, it is kept as the hook made it.
    assert!(!restore(f.repo.path(), id)?.whole);
    is_clean_on(&f, &wt, "elsewhere")?;
    assert_eq!(list(f.repo.path())?, []);
    Ok(())
}

#[test]
fn another_worktree_at_its_place_is_not_taken_for_it() -> Result<(), String> {
    let f = Fixture::new("settle another")?;
    let wt = f.open_worktree("topic")?;
    let listed = stopped_half_way(&f, &wt)?;
    let folder = wt.to_string_lossy().into_owned();
    f.repo.git(&["worktree", "remove", "--force", &folder])?;
    f.repo.git(&["worktree", "add", "-q", &folder, "topic"])?;
    let now = list(f.repo.path())?.pop().ok_or("not listed")?;
    assert!(now.occupied && !now.returned, "{now:?}");
    assert!(restore(f.repo.path(), &listed.record.id).is_err());
    is_clean_on(&f, &wt, "topic")
}

#[test]
fn nothing_moves_when_it_could_not_be_finished_later() -> Result<(), String> {
    let f = Fixture::new("settle unmarked")?;
    let wt = f.open_worktree("topic")?;
    let listed = put_away(&f, &wt)?;
    let kept = listed.retained.as_ref().ok_or("not retained")?;
    // As on a full disk: neither the mark nor `HEAD` can be written.
    let mark = kept.join("git-state/gitcraft-hibernated");
    std::fs::create_dir(&mark).map_err(text)?;
    assert!(restore(f.repo.path(), &listed.record.id).is_err());
    assert!(!wt.exists());
    assert_eq!(list(f.repo.path())?, std::slice::from_ref(&listed));
    std::fs::remove_dir(&mark).map_err(text)?;
    assert!(restore(f.repo.path(), &listed.record.id)?.whole);
    is_clean_on(&f, &wt, "topic")
}
