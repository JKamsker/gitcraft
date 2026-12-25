use std::path::PathBuf;

use super::{
    Undo, checkout_fast_forward_steps, checkout_pull_undo, checkout_remote_undo, remote_start,
    trails_remote,
};
use crate::git;
use crate::repo::OpKind;
use crate::repo::operations::run_steps;

#[test]
fn remote_branches_start_from_their_full_ref() {
    assert_eq!(remote_start("origin/x"), "refs/remotes/origin/x");
    assert_eq!(remote_start("remotes/origin/x"), "refs/remotes/origin/x");
    assert_eq!(remote_start("refs/remotes/o/x"), "refs/remotes/o/x");
}

/// A tag named like the remote-tracking branch is no obstacle to checking it out.
#[test]
fn a_tag_named_like_the_remote_branch_does_not_shadow_it() {
    let base = std::env::temp_dir().join(format!("gitcraft-cmd-tag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::create_dir_all(&base);
    let (up, clone) = (base.join("up"), base.join("clone"));
    let up_s = up.to_string_lossy().into_owned();
    let clone_s = clone.to_string_lossy().into_owned();
    let setup: [(Option<&std::path::Path>, Vec<&str>); 7] = [
        (None, vec!["init", "-q", "-b", "main", &up_s]),
        (
            Some(&up),
            vec![
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "a",
            ],
        ),
        (Some(&up), vec!["branch", "feat"]),
        (None, vec!["clone", "-q", &up_s, &clone_s]),
        (Some(&clone), vec!["config", "user.name", "t"]),
        (Some(&clone), vec!["config", "user.email", "t@t"]),
        (Some(&clone), vec!["tag", "origin/feat", "HEAD"]),
    ];
    let set_up = setup.iter().all(|(dir, args)| git::run(*dir, args).is_ok());
    let redo = match checkout_remote_undo("main", "feat", "origin/feat") {
        Undo::Custom { redo, .. } => redo,
        _ => Vec::new(),
    };
    let (result, _) = run_steps(&clone, &redo, OpKind::plain(), None);
    let merge = git::run(Some(&clone), &["config", "branch.feat.merge"]);
    let _ = std::fs::remove_dir_all(&base);
    assert!(set_up);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        merge.map(|m| m.trim().to_owned()),
        Ok("refs/heads/feat".to_owned())
    );
}

fn tracking(upstream: &str, track: &str) -> git::Branch {
    git::Branch {
        name: "feat".to_owned(),
        target: "a".to_owned(),
        is_head: false,
        upstream: upstream.to_owned(),
        track: track.to_owned(),
    }
}

/// Only a local branch tracking the remote one and merely behind it is brought up to it.
#[test]
fn only_a_tracking_branch_behind_its_remote_is_fast_forwarded() {
    let remote = "refs/remotes/origin/feat";
    assert!(trails_remote(
        &tracking("origin/feat", "[behind 3]"),
        remote
    ));
    // Level with it, with commits of its own, or tracking another branch: only switched to.
    assert!(!trails_remote(&tracking("origin/feat", ""), remote));
    assert!(!trails_remote(
        &tracking("origin/feat", "[ahead 1, behind 3]"),
        remote
    ));
    assert!(!trails_remote(
        &tracking("origin/feat", "[ahead 1]"),
        remote
    ));
    // As git spells it when a tag is called `origin/feat` too.
    assert!(trails_remote(
        &tracking("remotes/origin/feat", "[behind 3]"),
        remote
    ));
    assert!(!trails_remote(&tracking("fork/feat", "[behind 3]"), remote));
    assert!(!trails_remote(&tracking("", ""), remote));
}

/// Checking out a remote branch whose local one is stale lands on the remote's commit, and
/// undoing it puts the local branch back where it was.
#[test]
fn checking_out_a_remote_branch_brings_its_stale_local_branch_up_to_it() {
    let base = std::env::temp_dir().join(format!("gitcraft-cmd-ff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::create_dir_all(&base);
    let (up, clone) = (base.join("up"), base.join("clone"));
    let (up_s, clone_s) = (
        up.to_string_lossy().into_owned(),
        clone.to_string_lossy().into_owned(),
    );
    let commit = ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q"];
    let commit = |m: &'static str| [&commit[..], &["--allow-empty", "-m", m]].concat();
    let setup: Vec<(Option<&std::path::Path>, Vec<&str>)> = vec![
        (None, vec!["init", "-q", "-b", "main", &up_s]),
        (Some(&up), commit("a")),
        (Some(&up), vec!["branch", "feat"]),
        (None, vec!["clone", "-q", &up_s, &clone_s]),
        (
            Some(&clone),
            vec!["branch", "-q", "--track", "feat", "origin/feat"],
        ),
        (Some(&up), vec!["checkout", "-q", "feat"]),
        (Some(&up), commit("b")),
        (Some(&clone), vec!["fetch", "-q"]),
    ];
    let set_up = setup.iter().all(|(dir, args)| git::run(*dir, args).is_ok());
    let was = git::resolve(&clone, "refs/heads/feat");
    let tip = git::resolve(&clone, "refs/remotes/origin/feat");
    let was = was.clone().unwrap_or_default();
    let run = checkout_fast_forward_steps("feat", &was, "refs/remotes/origin/feat");
    let undo = checkout_pull_undo("main", "feat", &was, &run);
    let (result, kind) = run_steps(&clone, &run, OpKind::Normal(undo, String::new()), None);
    let head = git::run(Some(&clone), &["symbolic-ref", "--short", "HEAD"]);
    let moved = git::resolve(&clone, "refs/heads/feat");
    let undone = match kind {
        OpKind::Normal(Undo::Custom { undo, redo }, _) => {
            let entry = crate::repo::UndoEntry {
                id: 0,
                agent: None,
                label: "op".to_owned(),
                undo,
                redo,
                heads: None,
            };
            run_steps(&clone, &entry.undo, OpKind::Undo(entry.clone()), None).0
        }
        _ => Err("no undo".into()),
    };
    let back = git::resolve(&clone, "refs/heads/feat");
    let _ = std::fs::remove_dir_all(&base);
    assert!(set_up);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(head.map(|h| h.trim().to_owned()), Ok("feat".to_owned()));
    assert_ne!(Ok(was.clone()), tip);
    assert_eq!(moved, tip);
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(back, Ok(was));
}

/// A clone on `feat`, which is behind `origin/feat` by the commit that adds `new.txt`: its
/// folder, the clone, where `feat` is and where `origin/feat` is.
fn stale_clone(name: &str) -> Result<(PathBuf, PathBuf, String, String), String> {
    let base = std::env::temp_dir().join(format!("gitcraft-cmd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let (up, clone) = (base.join("up"), base.join("clone"));
    let (up_s, clone_s) = (up.to_string_lossy(), clone.to_string_lossy());
    git::run(None, &["init", "-q", "-b", "feat", &up_s])?;
    git::run(Some(&up), &["config", "user.name", "t"])?;
    git::run(Some(&up), &["config", "user.email", "t@t"])?;
    git::run(Some(&up), &["commit", "-q", "--allow-empty", "-m", "a"])?;
    git::run(None, &["clone", "-q", &up_s, &clone_s])?;
    std::fs::write(up.join("new.txt"), "theirs").map_err(|e| e.to_string())?;
    git::run(Some(&up), &["add", "new.txt"])?;
    git::run(Some(&up), &["commit", "-q", "-m", "b"])?;
    git::run(Some(&clone), &["fetch", "-q"])?;
    let was = git::resolve(&clone, "refs/heads/feat")?;
    let tip = git::resolve(&clone, "refs/remotes/origin/feat")?;
    Ok((base, clone, was, tip))
}

/// The branch already checked out is brought up to its remote too, whatever its `mergeOptions`
/// say, and undoing that puts it back.
#[test]
fn the_checked_out_stale_branch_is_fast_forwarded_and_undone() -> Result<(), String> {
    let (base, clone, was, tip) = stale_clone("ff-current")?;
    git::run(
        Some(&clone),
        &["config", "branch.feat.mergeOptions", "--squash"],
    )?;
    let run = checkout_fast_forward_steps("feat", &was, "refs/remotes/origin/feat");
    let undo = checkout_pull_undo("feat", "feat", &was, &run);
    let (result, kind) = run_steps(&clone, &run, OpKind::Normal(undo, String::new()), None);
    let moved = git::resolve(&clone, "refs/heads/feat");
    let OpKind::Normal(Undo::Custom { undo, .. }, _) = kind else {
        return Err("the fast-forward left nothing to undo".to_owned());
    };
    let undone = run_steps(&clone, &undo, OpKind::plain(), None).0;
    let back = git::resolve(&clone, "refs/heads/feat");
    let head = git::run(Some(&clone), &["symbolic-ref", "--short", "HEAD"]);
    let status = git::run(Some(&clone), &["status", "--porcelain"]);
    let _ = std::fs::remove_dir_all(&base);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(moved, Ok(tip));
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(back, Ok(was));
    assert_eq!(head.map(|h| h.trim().to_owned()), Ok("feat".to_owned()));
    assert_eq!(status.map(|s| s.trim().to_owned()), Ok(String::new()));
    Ok(())
}

/// An ignored file that the remote's commits would overwrite stops the fast-forward instead.
#[test]
fn a_fast_forward_does_not_overwrite_an_ignored_file() -> Result<(), String> {
    let (base, clone, was, _) = stale_clone("ff-ignored")?;
    let exclude = clone.join(".git").join("info").join("exclude");
    std::fs::write(exclude, "new.txt\n").map_err(|e| e.to_string())?;
    std::fs::write(clone.join("new.txt"), "mine").map_err(|e| e.to_string())?;
    let run = checkout_fast_forward_steps("feat", &was, "refs/remotes/origin/feat");
    let (result, _) = run_steps(&clone, &run, OpKind::plain(), None);
    let still = git::resolve(&clone, "refs/heads/feat");
    let kept = std::fs::read_to_string(clone.join("new.txt"));
    let _ = std::fs::remove_dir_all(&base);
    assert!(result.is_err());
    assert_eq!(still, Ok(was));
    assert_eq!(kept.ok().as_deref(), Some("mine"));
    Ok(())
}

#[test]
fn undoing_a_remote_checkout_keeps_commits_made_on_the_branch_since() {
    let dir = std::env::temp_dir().join(format!("gitcraft-remote-checkout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let start = [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["commit", "-q", "--allow-empty", "-m", "base"],
    ];
    for args in start {
        assert!(git::run(Some(&dir), args).is_ok());
    }
    let base = git::head(&dir);
    let setup = [
        &["remote", "add", "origin", "/nonexistent"][..],
        &["update-ref", "refs/remotes/origin/feat", &base],
        &["checkout", "-q", "-B", "main"],
    ];
    for args in setup {
        assert!(git::run(Some(&dir), args).is_ok());
    }
    let (undo, redo) = match checkout_remote_undo("main", "feat", "origin/feat") {
        Undo::Custom { undo, redo } => (undo, redo),
        _ => (Vec::new(), Vec::new()),
    };
    assert!(!undo.is_empty());
    let run = |steps: &[Vec<String>]| run_steps(&dir, steps, OpKind::plain(), None).0;
    // Nothing done on it: undoing deletes it.
    let checked_out = run(&redo);
    let undone = run(&undo);
    let gone = git::resolve(&dir, "refs/heads/feat").is_err();
    // A commit on it, made in the terminal: undoing must not delete the only branch it is on.
    let again = run(&redo);
    let work = git::run(Some(&dir), &["commit", "-q", "--allow-empty", "-m", "mine"]);
    let mine = git::head(&dir);
    let refused = run(&undo);
    let kept = git::resolve(&dir, "refs/heads/feat").ok();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(checked_out.is_ok() && undone.is_ok() && gone);
    assert!(again.is_ok() && work.is_ok());
    assert!(refused.is_err());
    assert_eq!(kept, Some(mine));
}
