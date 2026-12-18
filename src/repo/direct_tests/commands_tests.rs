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
