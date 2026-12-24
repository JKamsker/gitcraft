//! A branch that moves, or a hook that fails, while a worktree is on its way back.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use super::super::tests::Fixture;
use super::lasting_tests::{is_clean_on, put_away, text};
use super::{Detached, list, purge, restore};

/// A hook that runs while the commit is checked out.
fn hook(f: &Fixture, script: &str) -> Result<(), String> {
    let hooks = f.repo.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).map_err(text)?;
    let hook = hooks.join("post-checkout");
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
    hook(&f, "#!/bin/sh\ngit update-ref refs/heads/topic main\n")?;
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
    hook(&f, "#!/bin/sh\necho 'git-lfs was not found' >&2\nexit 2\n")?;
    let back = restore(f.repo.path(), id)?;
    let complaint = back.complaint.ok_or("not said")?;
    assert!(complaint.contains("git-lfs"), "{complaint}");
    assert_eq!(back.detached, None);
    assert_eq!(list(f.repo.path())?, []);
    is_clean_on(&f, &wt, "topic")
}
