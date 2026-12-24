//! Putting aside and bringing back in repositories that aren't plain: what Git has, or hasn't,
//! of the objects there, and how many it is asked for.
use super::*;

/// `mid_merge`'s merge in a clone that fetched no file it didn't need, its remote away.
fn partial(name: &str) -> Result<Repo, String> {
    let from = mid_merge(&format!("{name}-from"))?;
    from.git(&["merge", "--abort"]).ok();
    from.git(&["reset", "-q", "--hard"])?;
    // One the user's side deleted and the other changed: its base is never fetched.
    from.git(&["checkout", "-q", "side"])?;
    from.commit("side again", &[("notes.txt", Some("notes of side\n"))])?;
    from.git(&["checkout", "-q", "main"])?;
    from.commit("main again", &[("notes.txt", None)])?;
    from.git(&["config", "uploadpack.allowFilter", "true"])?;
    let clone = Repo::new(name)?;
    let url = format!("file://{}", from.path().display());
    clone.git(&["remote", "add", "origin", &url])?;
    clone.git(&["fetch", "-q", "--filter=blob:none", "origin"])?;
    // As in a terminal, where Git fetches what it needs; the app's own reads never do.
    let fetching = |args: &[&str]| {
        let mut git = std::process::Command::new("git");
        let done = git.arg("-C").arg(clone.path()).args(args).output();
        done.map(|o| o.status.success()).map_err(|e| e.to_string())
    };
    assert!(fetching(&["checkout", "-q", "-B", "main", "origin/main"])?);
    assert!(!fetching(&["merge", "-q", "origin/side"])?);
    assert_eq!(unmerged(clone.path())?, 8);
    write(clone.path(), "b.txt", "b by hand\n")?;
    clone.git(&["add", "b.txt"])?;
    Ok(clone) // `from` is removed here: nothing can be fetched any more.
}

#[test]
fn a_partial_clone_puts_aside_and_brings_back_offline() -> Result<(), String> {
    let repo = partial("park-partial")?;
    let absent = [
        "rev-list",
        "--objects",
        "--missing=print",
        "--no-walk",
        "HEAD~1",
    ];
    assert!(repo.git(&absent)?.contains('?'), "all was fetched");
    let before = state(&repo)?;
    let parked = park(repo.path(), "p1", &["a.txt".to_owned()])?;
    assert_eq!(list(repo.path())?, vec![parked.clone()]);
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    // Without its remote Git no longer knows that files were left out on purpose.
    let parked = park(repo.path(), "p2", &["a.txt".to_owned()])?;
    repo.git(&["remote", "remove", "origin"])?;
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    drop_to_branch(repo.path(), &parked)?;
    Ok(())
}

/// A submodule the merge doesn't touch is a folder among the tracked files.
#[test]
fn a_merge_beside_a_submodule_comes_back() -> Result<(), String> {
    let repo = mid_merge("park-beside-submodule")?;
    repo.git(&["merge", "--abort"]).ok();
    repo.git(&["reset", "-q", "--hard"])?;
    let sub = repo.path().join("sub");
    std::fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
    let in_sub = |args: &[&str]| crate::git::run(Some(&sub), args);
    in_sub(&["init", "-q"])?;
    let user = ["-c", "user.name=t", "-c", "user.email=t@t"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "s"];
    let unsigned = ["-c", "commit.gpgSign=false"];
    in_sub(&[&user[..], &unsigned, &commit].concat())?;
    repo.commit("sub", &[])?;
    assert!(repo.git(&["ls-files", "-s", "sub"])?.starts_with("160000"));
    assert!(repo.git(&["merge", "-q", "side"]).is_err());
    let before = state(&repo)?;
    let parked = park(repo.path(), "s2", &["a.txt".to_owned()])?;
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    Ok(())
}

/// More conflicts than a command line takes ids, on Windows: it allows
/// 32,767 characters, and each file has three versions.
#[test]
fn a_merge_with_hundreds_of_conflicts_is_put_aside() -> Result<(), String> {
    let repo = Repo::new("park-many")?;
    let names: Vec<String> = (0..300).map(|n| format!("f{n}.txt")).collect();
    let commit = |side: &str| {
        let texts: Vec<String> = names.iter().map(|n| format!("{n} {side}\n")).collect();
        let files = names.iter().zip(&texts);
        let files: Vec<_> = files.map(|(n, t)| (n.as_str(), Some(t.as_str()))).collect();
        repo.commit(side, &files)
    };
    commit("base")?;
    repo.git(&["checkout", "-q", "-b", "side"])?;
    commit("side")?;
    repo.git(&["checkout", "-q", "main"])?;
    commit("main")?;
    assert!(repo.git(&["merge", "-q", "side"]).is_err());
    let parked = park(repo.path(), "m1", &names)?;
    assert_eq!(parked.unmerged, names.len() * 3);
    bring_back(repo.path(), &parked)?;
    assert_eq!(unmerged(repo.path())?, names.len() * 3);
    Ok(())
}
