use std::path::Path;

use super::*;
use crate::git;
use crate::repo::ops;

fn run_all(dir: &Path, steps: &[Vec<String>]) -> bool {
    steps.iter().all(|op| {
        let args: Vec<&str> = op.iter().map(String::as_str).collect();
        git::run(Some(dir), &args).is_ok()
    })
}

/// Deleting a branch here and on the remote leaves both alone once someone pushed to the
/// remote one since the last fetch: their commits are not ours to delete.
#[test]
fn remote_branch_pushed_to_since_is_not_deleted() {
    let base = std::env::temp_dir().join(format!("gitcraft-delete-both-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, bare) = (base.join("r"), base.join("remote.git"));
    let _ = std::fs::create_dir_all(&dir);
    let git = |args: &[&str]| git::run(Some(&dir), args);
    assert!(git::run(None, &["init", "-q", "--bare", &bare.to_string_lossy()]).is_ok());
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["commit", "-q", "--allow-empty", "-m", "base"],
        &["remote", "add", "origin", &bare.to_string_lossy()],
        &["branch", "feat"],
        &["push", "-q", "origin", "feat"],
    ] {
        assert!(git(args).is_ok(), "{args:?}");
    }
    let seen = git(&["rev-parse", "refs/remotes/origin/feat"]).unwrap_or_default();
    // Someone else's commit on the remote branch, not fetched here.
    let theirs =
        git(&["commit-tree", "-p", "HEAD", "-m", "theirs", "HEAD^{tree}"]).unwrap_or_default();
    let to = format!("{}:refs/heads/feat", theirs.trim());
    assert!(git(&["push", "-q", &bare.to_string_lossy(), &to]).is_ok());
    let local = || git(&["rev-parse", "--verify", "-q", "refs/heads/feat"]).is_ok();
    // Forced: the push goes first, and is refused, so the branch here stays too.
    let forced = run_all(
        &dir,
        &delete_both("-D", "feat", "origin", "feat", seen.trim()).encode(),
    );
    let kept_forced = local();
    // Not forced: the branch here, merged, goes; the remote one stays.
    let plain = run_all(
        &dir,
        &delete_both("-d", "feat", "origin", "feat", seen.trim()).encode(),
    );
    let kept_plain = local();
    let remote = git::run(Some(&bare), &["rev-parse", "refs/heads/feat"]).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&base);
    assert!(!forced && kept_forced);
    assert!(!plain && !kept_plain);
    assert_eq!(remote.trim(), theirs.trim());
}

/// Undoing a delete here and on the remote that fails (the remote out of reach) can be done
/// again later: it does not stop at making the branch here again.
#[test]
fn undoing_a_delete_on_the_remote_can_be_tried_again() {
    let base =
        std::env::temp_dir().join(format!("gitcraft-undo-delete-both-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, bare, away) = (
        base.join("r"),
        base.join("remote.git"),
        base.join("away.git"),
    );
    let _ = std::fs::create_dir_all(&dir);
    let git = |args: &[&str]| git::run(Some(&dir), args);
    assert!(git::run(None, &["init", "-q", "--bare", &bare.to_string_lossy()]).is_ok());
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["commit", "-q", "--allow-empty", "-m", "base"],
        &["remote", "add", "origin", &bare.to_string_lossy()],
        &["branch", "feat"],
        &["push", "-q", "origin", "feat"],
    ] {
        assert!(git(args).is_ok(), "{args:?}");
    }
    let at = git::head(&dir);
    let undo = delete_both_undo(
        OperationPlan::default().git(&["branch", "--", "feat", &at]),
        "origin",
        &format!("{at}:refs/heads/feat"),
        Vec::new(),
    )
    .encode();
    let deleted = run_all(
        &dir,
        &delete_both("-D", "feat", "origin", "feat", &at).encode(),
    );
    // Out of reach: the undo fails…
    let moved = std::fs::rename(&bare, &away);
    let failed = !run_all(&dir, &undo);
    let back = std::fs::rename(&away, &bare);
    // …and goes through once the remote is back.
    let undone = run_all(&dir, &undo);
    let local = git::resolve(&dir, "refs/heads/feat").ok();
    let remote = git::run(Some(&bare), &["rev-parse", "refs/heads/feat"]).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&base);
    assert!(deleted && moved.is_ok() && failed && back.is_ok());
    assert!(undone);
    assert_eq!(local.as_deref(), Some(at.as_str()));
    assert_eq!(remote.trim(), at);
}

/// Redoing a branch's delete, once undone, leaves it alone after it got a commit since:
/// `-D` would throw that away.
#[test]
fn redoing_a_delete_keeps_commits_made_on_the_branch_since() {
    use crate::repo::operations::run_steps;
    use crate::repo::{OpKind, UndoEntry};
    let dir = std::env::temp_dir().join(format!("gitcraft-redo-delete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let git = |args: &[&str]| git::run(Some(&dir), args);
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["commit", "-q", "--allow-empty", "-m", "base"],
        &["branch", "feat"],
    ] {
        assert!(git(args).is_ok(), "{args:?}");
    }
    let at = git::head(&dir);
    let entry = UndoEntry {
        id: 0,
        label: "Delete branch".to_owned(),
        undo: ops(&[&["branch", "--", "feat", &at]]),
        redo: redo_delete("feat", ops(&[&["branch", "-D", "--", "feat"]])),
        heads: None,
        agent: None,
    };
    let deleted = run_all(&dir, &ops(&[&["branch", "-D", "--", "feat"]]));
    let (undone, kind) = run_steps(&dir, &entry.undo, OpKind::Undo(entry.clone()), None);
    // The redo, expecting the branch where undoing put it.
    let redo = match kind {
        OpKind::Undo(e) => e.redo,
        _ => Vec::new(),
    };
    // A commit on it, made elsewhere.
    let mine = git(&["commit-tree", "-p", "feat", "-m", "mine", "HEAD^{tree}"]).unwrap_or_default();
    let moved = git(&["update-ref", "refs/heads/feat", mine.trim()]);
    let (redone, _) = run_steps(&dir, &redo, OpKind::Redo(entry.clone()), None);
    let kept = git::resolve(&dir, "refs/heads/feat").ok();
    // Back where undo left it, redo deletes it.
    let back = git(&["update-ref", "refs/heads/feat", &at]);
    let (again, _) = run_steps(&dir, &redo, OpKind::Redo(entry), None);
    let gone = git::resolve(&dir, "refs/heads/feat").is_err();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(deleted && undone.is_ok() && moved.is_ok() && back.is_ok());
    assert!(!redo.is_empty());
    assert!(redone.is_err());
    assert_eq!(kept.as_deref(), Some(mine.trim()));
    assert!(again.is_ok() && gone);
}
