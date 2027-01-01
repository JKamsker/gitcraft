//! Removing a worktree never takes commits along that only it held, unless asked to.
use super::*;
use crate::git::stack::test_repo::TestRepo;

/// A detached worktree of `repo`, in the folder returned, with a commit of its own (returned
/// too).
fn loose(repo: &TestRepo) -> Result<(String, String), String> {
    repo.commit("a.txt", "a\n", "a")?;
    let folder = repo.path().with_extension("detached ü");
    let arg = folder.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-q", "--detach", &arg])?;
    repo.git(&[
        "-C",
        &arg,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "only here",
    ])?;
    let head = repo.git(&["-C", &arg, "rev-parse", "HEAD"])?;
    Ok((arg, head.trim().to_owned()))
}

/// Removes it as the worktree's menu does (its steps are pinned there).
fn remove(repo: &TestRepo, folder: &str, force: bool) -> Result<String, String> {
    let steps = if force {
        git_op(&["worktree", "remove", "--force", "--force", folder])
    } else {
        git_op(&["worktree", "remove", folder])
    };
    run_steps(repo.path(), &steps, OpKind::plain(), None).0
}

#[test]
fn a_worktree_with_commits_on_no_branch_is_only_removed_when_forced() -> Result<(), String> {
    let repo = TestRepo::new("remove loose worktree")?;
    let (folder, head) = loose(&repo)?;
    let refused = remove(&repo, &folder, false);
    let there = Path::new(&folder).exists();
    let forced = remove(&repo, &folder, true);
    let gone = !Path::new(&folder).exists();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.contains(crate::repo::short(&head))),
        "{refused:?}"
    );
    assert!(there);
    assert!(forced.is_ok(), "{forced:?}");
    assert!(gone);
    Ok(())
}

#[test]
fn a_worktree_whose_commits_a_branch_holds_is_removed() -> Result<(), String> {
    let repo = TestRepo::new("remove held worktree")?;
    let (folder, head) = loose(&repo)?;
    repo.git(&["branch", "keeps", &head])?;
    let removed = remove(&repo, &folder, false);
    let gone = !Path::new(&folder).exists();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(removed.is_ok(), "{removed:?}");
    assert!(gone);
    Ok(())
}

/// The folder is on a drive that is away: git would remove it without a word too.
#[test]
fn a_worktree_that_is_away_keeps_its_commits_too() -> Result<(), String> {
    let repo = TestRepo::new("remove away worktree")?;
    let (folder, _) = loose(&repo)?;
    let away = format!("{folder} away");
    std::fs::rename(&folder, &away).map_err(|e| e.to_string())?;
    let refused = remove(&repo, &folder, false);
    std::fs::rename(&away, &folder).map_err(|e| e.to_string())?;
    let back = repo.git(&["-C", &folder, "log", "-1", "--format=%s"]);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(back?.trim(), "only here");
    Ok(())
}

/// Git's list spells a folder its own way (`C:/x` for `C:\x`): it is the same one.
#[test]
fn a_folder_spelled_another_way_is_the_same_worktree() -> Result<(), String> {
    let repo = TestRepo::new("remove spelled worktree")?;
    let (folder, _) = loose(&repo)?;
    let path = Path::new(&folder);
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err("no folder".into());
    };
    let other = format!("{}/./{}", parent.display(), name.to_string_lossy());
    let refused = remove(&repo, &other, false);
    let there = path.exists();
    let _ = std::fs::remove_dir_all(path);
    assert!(refused.is_err(), "{refused:?}");
    assert!(there);
    Ok(())
}
