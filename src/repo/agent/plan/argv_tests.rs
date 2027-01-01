//! The exact argv each agent request plans (#193), in a real repository, taken from the
//! producers before they built typed steps.
use std::path::{Path, PathBuf};

use super::{Plan, plan};
use crate::git;
use crate::mcp::wire::{ResetMode, WriteOp};
use crate::repo::operations::read_back;
use crate::repo::{Undo, ops};

const ON_MAIN: [&str; 3] = ["\0expect-symref", "HEAD", "refs/heads/main"];

/// A repository on `main` with three commits of `a.txt`, removed when dropped.
struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    fn new(name: &str) -> Result<Self, String> {
        let dir =
            std::env::temp_dir().join(format!("gitcraft-agent-argv-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let repo = Repo(dir);
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "t"],
            &["config", "user.email", "t@t"],
            &["config", "commit.gpgsign", "false"],
            &["config", "core.autocrlf", "false"],
        ] {
            git::run(Some(repo.path()), args)?;
        }
        for text in ["one\n", "two\n", "three\n"] {
            repo.write("a.txt", text)?;
            git::run(Some(repo.path()), &["add", "-A"])?;
            git::run(Some(repo.path()), &["commit", "-q", "-m", text.trim()])?;
        }
        Ok(repo)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, file: &str, text: &str) -> Result<(), String> {
        std::fs::write(self.0.join(file), text).map_err(|e| e.to_string())
    }

    fn at(&self, rev: &str) -> Result<String, String> {
        git::run(Some(&self.0), &["rev-parse", rev]).map(|s| s.trim().to_owned())
    }

    fn plan(&self, op: WriteOp) -> Result<Plan, String> {
        plan(&self.0, &op)
    }
}

fn custom(undo: &[&[&str]], redo: &[&[&str]]) -> Undo {
    Undo::Custom {
        undo: ops(undo),
        redo: ops(redo),
    }
}

#[test]
fn staging_and_unstaging_plan_the_same_argv() -> Result<(), String> {
    let repo = Repo::new("index")?;
    repo.write("a.txt", "four\n")?;
    let paths = || vec!["a.txt".to_owned()];
    let add: &[&str] = &["--literal-pathspecs", "add", "-A", "--", "a.txt"];
    let reset: &[&str] = &["--literal-pathspecs", "reset", "-q", "--", "a.txt"];
    let stage = repo.plan(WriteOp::Stage { paths: paths() })?;
    assert_eq!(stage.ops, ops(&[add]));
    assert_eq!(stage.undo, custom(&[reset], &[add]));
    git::run(Some(repo.path()), &["add", "a.txt"])?;
    let entry = format!("100644,{},a.txt", repo.at(":a.txt")?);
    let unstage = repo.plan(WriteOp::Unstage { paths: paths() })?;
    assert_eq!(unstage.ops, ops(&[reset]));
    let put = ["update-index", "--add", "--cacheinfo", &entry];
    assert_eq!(unstage.undo, custom(&[reset, &put], &[reset]));
    let commit = |amend| {
        repo.plan(WriteOp::Commit {
            message: "-m\n\nbody".to_owned(),
            amend,
        })
        .map(|plan| plan.ops)
    };
    assert_eq!(commit(false)?, ops(&[&["commit", "-m", "-m\n\nbody"]]));
    assert_eq!(
        commit(true)?,
        ops(&[&["commit", "--amend", "-m", "-m\n\nbody"]])
    );
    Ok(())
}

#[test]
fn branch_requests_plan_the_same_argv() -> Result<(), String> {
    let repo = Repo::new("branches")?;
    let head = repo.at("HEAD")?;
    git::run(Some(repo.path()), &["branch", "side", "HEAD^"])?;
    let side = repo.at("side")?;
    for checkout in [true, false] {
        let made = repo.plan(WriteOp::CreateBranch {
            name: "new".to_owned(),
            start: None,
            checkout,
        })?;
        let guard: &[&str] = &["\0expect", "refs/heads/new", &head];
        let delete: &[&str] = &["branch", "-D", "--", "new"];
        let (create, undo): (&[&str], &[&[&str]]) = if checkout {
            (
                &["switch", "--no-overwrite-ignore", "-c", "new", &head],
                &[
                    guard,
                    &["checkout", "--no-overwrite-ignore", "main", "--"],
                    delete,
                ],
            )
        } else {
            (&["branch", "new", &head], &[guard, delete])
        };
        assert_eq!(made.ops, ops(&[create]));
        assert_eq!(made.undo, custom(undo, &[create]));
    }
    let renamed = repo.plan(WriteOp::RenameBranch {
        from: "side".to_owned(),
        to: "other".to_owned(),
    })?;
    let rename: &[&str] = &["branch", "-m", "side", "other"];
    assert_eq!(renamed.ops, ops(&[rename]));
    assert_eq!(
        renamed.undo,
        custom(&[&["branch", "-m", "other", "side"]], &[rename])
    );
    let switched = repo.plan(WriteOp::Checkout {
        branch: "side".to_owned(),
    })?;
    let there: &[&str] = &["checkout", "--no-overwrite-ignore", "side", "--"];
    assert_eq!(switched.ops, ops(&[there]));
    assert_eq!(
        switched.undo,
        custom(
            &[&["checkout", "--no-overwrite-ignore", "main", "--"]],
            &[there]
        )
    );
    for (force, flag) in [(false, "-d"), (true, "-D")] {
        let deleted = repo.plan(WriteOp::DeleteBranch {
            name: "side".to_owned(),
            force,
        })?;
        assert_eq!(
            deleted.ops,
            ops(&[
                &["\0expect", "refs/heads/side", &side],
                &["branch", flag, "--", "side"]
            ])
        );
        assert_eq!(
            deleted.undo,
            custom(
                &[&["branch", "--", "side", &side]],
                &[
                    &["\0expect", "refs/heads/side", ""],
                    &["branch", "-D", "--", "side"]
                ]
            )
        );
    }
    Ok(())
}

#[test]
fn history_requests_plan_the_same_argv() -> Result<(), String> {
    let repo = Repo::new("history")?;
    let (head, base) = (repo.at("HEAD")?, repo.at("HEAD^")?);
    let at_head: &[&str] = &["\0expect", "HEAD", &head];
    let picked = repo.plan(WriteOp::CherryPick {
        commit: base.clone(),
    })?;
    assert_eq!(picked.ops, ops(&[&["cherry-pick", &base]]));
    let reverted = repo.plan(WriteOp::Revert {
        commit: base.clone(),
    })?;
    assert_eq!(reverted.ops, ops(&[&["revert", "--no-edit", &base]]));
    for (mode, flag) in [
        (ResetMode::Soft, "--soft"),
        (ResetMode::Mixed, "--mixed"),
        (ResetMode::Hard, "--hard"),
    ] {
        let reset = repo.plan(WriteOp::Reset {
            commit: base.clone(),
            mode,
        })?;
        assert_eq!(
            reset.ops,
            ops(&[&ON_MAIN, at_head, &["reset", flag, &base]])
        );
    }
    let dropped = repo.plan(WriteOp::DropCommit {
        commit: base.clone(),
    })?;
    assert_eq!(dropped.ops[..2], ops(&[&ON_MAIN, at_head]));
    assert!(dropped.ops[2].iter().any(|word| word == "rebase"));
    assert_eq!(
        read_back(&dropped.ops),
        [
            "expect-symref HEAD refs/heads/main",
            &format!("expect-ref HEAD {head}"),
            "git"
        ]
    );
    repo.write("a.txt", "four\n")?;
    let push = ["stash", "push", "--include-untracked", "-m", "wip"];
    let stashed = repo.plan(WriteOp::Stash {
        message: " wip ".to_owned(),
    })?;
    assert_eq!(stashed.ops, ops(&[&push]));
    let pop: &[&str] = &["stash", "pop", "--index"];
    assert_eq!(
        stashed.undo,
        custom(&[&["\0expect", "refs/stash", ""], pop], &[&push])
    );
    Ok(())
}

#[test]
fn pushes_plan_the_same_argv() -> Result<(), String> {
    let repo = Repo::new("push")?;
    let (head, old) = (repo.at("HEAD")?, repo.at("HEAD^")?);
    // Only planned: nothing is sent, so the remote needn't be there.
    git::run(
        Some(repo.path()),
        &["remote", "add", "origin", "/nonexistent/remote"],
    )?;
    let guard: &[&str] = &["\0expect", "refs/heads/main", &head];
    let refspec = "refs/heads/main:refs/heads/main";
    let publish = repo.plan(WriteOp::Push { force: false })?;
    assert_eq!(
        publish.ops,
        ops(&[guard, &["push", "-u", "origin", refspec]])
    );
    for args in [
        &["update-ref", "refs/remotes/origin/main", &old][..],
        &["branch", "-q", "-u", "origin/main"],
    ] {
        git::run(Some(repo.path()), args)?;
    }
    let plain = repo.plan(WriteOp::Push { force: false })?;
    assert_eq!(plain.ops, ops(&[guard, &["push", "origin", refspec]]));
    let forced = repo.plan(WriteOp::Push { force: true })?;
    let lease = format!("--force-with-lease=refs/heads/main:{old}");
    assert_eq!(
        forced.ops,
        ops(&[guard, &["push", &lease, "origin", refspec]])
    );
    Ok(())
}
