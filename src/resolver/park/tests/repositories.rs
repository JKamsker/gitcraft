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
        done.map_err(|e| e.to_string())
    };
    let checkout = fetching(&["checkout", "-q", "-B", "main", "origin/main"])?;
    assert!(checkout.status.success(), "{checkout:?}");
    // Git looks for the files with conflict markers that it has just written in a listing of loose
    // objects read before that, if the base's commit id begins with the same byte. It then asks
    // the remote for them and the merge dies, about once in 130 runs. So they are there already.
    for side in ["a", "b"] {
        let text =
            format!("<<<<<<< HEAD\n{side} main\n=======\n{side} side\n>>>>>>> origin/side\n");
        write(clone.path(), "marked", &text)?;
        clone.git(&["hash-object", "-w", "marked"])?;
    }
    std::fs::remove_file(clone.path().join("marked")).map_err(|e| e.to_string())?;
    let merge = fetching(&["merge", "-q", "origin/side"])?;
    assert!(!merge.status.success(), "{merge:?}");
    // A merge that failed for another reason than its conflicts says so here.
    assert_eq!(unmerged(clone.path())?, 8, "{merge:?}");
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

/// An object of the incoming side that an older version left loose, and a power cut then
/// empty: nothing brought back needs it. What only was staged is needed, so refused.
#[test]
fn only_what_is_read_must_be_whole() -> Result<(), String> {
    use super::snapshot_pins::{loose, unpacked, writable};
    for bring in [true, false] {
        let (repo, parked, before) = unpacked("park-empty-incoming", "e1")?;
        let theirs = loose(&repo, &format!("{}^2:a.txt", parked.snapshot))?;
        writable(&theirs)?;
        std::fs::write(&theirs, b"").map_err(|e| e.to_string())?;
        if bring {
            bring_back(repo.path(), &parked)?;
            assert_eq!(state(&repo)?, before);
        } else {
            drop_to_branch(repo.path(), &parked)?;
        }
        assert_eq!(list(repo.path())?, vec![parked]);
    }
    let repo = mid_merge("park-empty-staged")?;
    write(repo.path(), "b.txt", "staged only\n")?;
    repo.git(&["add", "b.txt"])?;
    let staged = loose(&repo, ":b.txt")?;
    write(repo.path(), "b.txt", "changed after\n")?;
    let parked = park(repo.path(), "e2", &["a.txt".to_owned()])?;
    pins::intact(repo.path(), &parked.snapshot)?;
    let packs = repo.path().join(".git/objects/pack");
    for pack in std::fs::read_dir(packs).map_err(|e| e.to_string())? {
        let pack = pack.map_err(|e| e.to_string())?.path();
        writable(&pack)?;
        std::fs::remove_file(pack).map_err(|e| e.to_string())?;
    }
    writable(&staged)?;
    std::fs::write(&staged, b"").map_err(|e| e.to_string())?;
    let refused = bring_back(repo.path(), &parked);
    assert!(refused.is_err_and(|e| e.contains("nothing was changed")));
    Ok(())
}

/// Another Git's `packed-refs.lock` stops the last step, a ref's deletion: all else is done.
#[test]
fn a_ref_that_cannot_be_deleted_yet_is_no_failure() -> Result<(), String> {
    let repo = mid_merge("park-foreign-lock")?;
    let before = state(&repo)?;
    let parked = park(repo.path(), "l1", &["a.txt".to_owned()])?;
    let lock = repo.path().join(".git/packed-refs.lock");
    repo.git(&["pack-refs", "--all"])?;
    std::fs::write(&lock, "").map_err(|e| e.to_string())?;
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    let branch = drop_to_branch(repo.path(), &parked)?;
    assert_eq!(repo.rev(&format!("refs/heads/{branch}"))?, parked.snapshot);
    assert!(lock.is_file(), "not ours to remove");
    assert!(repo.rev(&parked.ref_name()).is_ok());
    std::fs::remove_file(&lock).map_err(|e| e.to_string())?;
    assert_eq!(list(repo.path())?, vec![parked.clone()]);
    assert!(repo.rev(&parked.ref_name()).is_err());
    Ok(())
}

/// A name that can't be kept, of a file the merge leaves alone or deletes, is found out before
/// the worktree is cleared.
#[cfg(target_os = "linux")]
#[test]
fn an_odd_name_is_refused_while_nothing_has_changed() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let odd = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
    for (n, name) in ["-dash.txt".as_ref(), odd].into_iter().enumerate() {
        let repo = mid_merge(&format!("park-odd-name-{n}"))?;
        repo.git(&["reset", "-q", "--hard"])?;
        repo.git(&["checkout", "-q", "side"])?;
        std::fs::write(repo.path().join(name), "odd\n").map_err(|e| e.to_string())?;
        repo.commit("odd", &[("other.txt", Some("other\n"))])?;
        repo.git(&["checkout", "-q", "main"])?;
        repo.git(&["merge", "-q", "-X", "ours", "side"])?;
        // Deleted by the side merged next, if it can be named.
        repo.git(&["checkout", "-q", "-b", "later"])?;
        let gone = name == "-dash.txt";
        repo.commit("later", &[("a.txt", Some("a later\n"))])?;
        if gone {
            repo.git(&["rm", "-q", "--", "-dash.txt"])?;
            repo.git(&["commit", "-q", "-m", "gone"])?;
        }
        repo.git(&["checkout", "-q", "main"])?;
        repo.commit("again", &[("a.txt", Some("a again\n"))])?;
        assert!(repo.git(&["merge", "-q", "later"]).is_err());
        let before = state(&repo)?;
        let refused = park(repo.path(), "o1", &["a.txt".to_owned()]);
        assert!(
            refused.as_ref().is_err_and(|e| e.contains("name")),
            "{refused:?}"
        );
        assert_eq!(state(&repo)?, before);
        assert!(!folder(repo.path(), "o1")?.exists());
    }
    Ok(())
}

/// The old way to write `HEAD`, as a link, its branch only in `packed-refs`.
#[cfg(unix)]
#[test]
fn a_head_that_is_a_link_is_no_obstacle() -> Result<(), String> {
    let repo = mid_merge("park-linked-head")?;
    let before = state(&repo)?;
    let head = repo.path().join(".git/HEAD");
    std::fs::remove_file(&head).map_err(|e| e.to_string())?;
    std::os::unix::fs::symlink("refs/heads/main", &head).map_err(|e| e.to_string())?;
    repo.git(&["pack-refs", "--all"])?;
    let parked = park(repo.path(), "h1", &["a.txt".to_owned()])?;
    repo.git(&["pack-refs", "--all"])?;
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    Ok(())
}
