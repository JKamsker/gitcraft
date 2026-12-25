//! A push that the push checks cannot see is refused before its plan runs anything. No producer
//! writes one; a hand-edited undo history can.
use super::*;
use std::path::PathBuf;

/// A repository one commit ahead of its bare `origin`.
fn world() -> Result<(tempfile::TempDir, PathBuf, PathBuf), String> {
    let root = tempfile::tempdir().map_err(|e| e.to_string())?;
    let (repo, remote) = (root.path().join("repo"), root.path().join("remote.git"));
    for (dir, init) in [
        (&repo, &["init", "-q", "-b", "main"][..]),
        (&remote, &["init", "-q", "--bare", "-b", "main"]),
    ] {
        std::fs::create_dir(dir).map_err(|e| e.to_string())?;
        git::run(Some(dir), init)?;
    }
    let url = remote.to_string_lossy();
    for args in [
        &["config", "user.name", "T"][..],
        &["config", "user.email", "t@t"],
        &["config", "commit.gpgsign", "false"],
        &["config", "core.hooksPath", ".git/hooks"],
        &["remote", "add", "origin", &url],
        &["commit", "-q", "--allow-empty", "-m", "first"],
        &["push", "-q", "origin", "main"],
        &["commit", "-q", "--allow-empty", "-m", "second"],
    ] {
        git::run(Some(&repo), args)?;
    }
    Ok((root, repo, remote))
}

#[test]
fn a_push_the_checks_cannot_see_runs_nothing() -> Result<(), String> {
    let refspec = "main:main";
    let (root, repo, remote) = world()?;
    let folder = repo.to_string_lossy();
    let git_dir = format!("--git-dir={}", repo.join(".git").display());
    for hidden in [
        &[TRY, "optional", "push", "origin", refspec][..],
        &[TRY, "optional", "-c", "x.y=z", "push", "origin", refspec],
        &[TRY, "optional", "--no-pager", "push", "origin", refspec],
        &["--no-pager", "push", "origin", refspec],
        &["-C", &folder, "push", "origin", refspec],
        &[&git_dir, "push", "origin", refspec],
        // Options of Git that gitcraft's own reader does not know.
        &["--no-advice", "push", "origin", refspec],
        &[TRY, "optional", "--no-advice", "push", "origin", refspec],
    ] {
        let steps = ops(&[&["branch", "made"], hidden]);
        assert!(!crate::push_preflight::has_push(&steps), "{hidden:?}");
        let saved: UndoEntry = serde_json::from_value(serde_json::json!({
            "label": "Edited", "undo": steps, "redo": steps, "heads": null
        }))
        .map_err(|e| e.to_string())?;
        let before = git::run(Some(&remote), &["rev-parse", "main"])?;
        for kind in [
            OpKind::plain(),
            OpKind::Undo(saved.clone()),
            OpKind::Redo(saved.clone()),
        ] {
            let (result, _, stopped) = run_steps_counted(&repo, &steps, kind, None, false, None);
            let after = git::run(Some(&remote), &["rev-parse", "main"])?;
            assert_eq!(after, before, "{hidden:?} was pushed: {result:?}");
            assert!(result.is_err(), "{hidden:?}: {result:?}");
            assert_eq!(stopped, 0, "{hidden:?}");
            let made = git::run(Some(&repo), &["rev-parse", "--verify", "-q", "made"]);
            assert!(made.is_err(), "{hidden:?} ran its first step");
        }
    }
    drop(root);
    Ok(())
}

#[test]
fn a_push_the_checks_see_and_a_step_that_only_names_one_still_run() -> Result<(), String> {
    for step in [
        &["push", "origin", "main"][..],
        &["-c", "push.default=simple", "push", "-u", "origin", "main"],
        &["branch", "push"],
        &["-C", "push", "status"],
        &[TRY, "optional", "fetch", "origin", "push"],
        &[TRY, "optional", "branch", "push"],
        &["stash", "push", "--staged"],
    ] {
        check_command_envelopes(&ops(&[step]), false, &mut |_| Ok(String::new()))
            .map_err(|error| format!("{step:?}: {error}"))?;
    }
    Ok(())
}
