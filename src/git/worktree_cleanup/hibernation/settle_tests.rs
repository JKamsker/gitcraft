//! A branch that moves, or a hook that fails, while a worktree is on its way back.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use super::super::tests::Fixture;
use super::lasting_tests::{is_clean_on, put_away, text};
use super::{Detached, list, purge, restore};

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
