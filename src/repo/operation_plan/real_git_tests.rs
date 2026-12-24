//! Plans run by real Git, stopped where a plan can stop (#193): canceled between two steps or in
//! the middle of one, refused because a ref moved since the plan was built, or signed out at a
//! step in the middle. What the timeline then undoes and redoes is in
//! `timeline/plan_replay_tests.rs`.
use super::*;
use std::path::PathBuf;

struct World {
    /// Removed with everything in it when the test ends.
    _root: tempfile::TempDir,
    repo: PathBuf,
}

/// A repository on `main` with two commits and the branch `other` on the first.
fn world() -> Result<World, String> {
    let root = tempfile::tempdir().map_err(|e| e.to_string())?;
    let repo = root.path().join("répo with space");
    std::fs::create_dir(&repo).map_err(|e| e.to_string())?;
    let world = World { _root: root, repo };
    world.git(&["init", "-q", "-b", "main"])?;
    world.git(&["config", "user.name", "Tëst Üser"])?;
    world.git(&["config", "user.email", "t@t"])?;
    // Whatever the machine has of its own.
    world.git(&["config", "commit.gpgsign", "false"])?;
    world.git(&["config", "core.hooksPath", ".git/hooks"])?;
    world.commit("first")?;
    world.git(&["branch", "other"])?;
    world.commit("second")?;
    Ok(world)
}

impl World {
    fn git(&self, args: &[&str]) -> Result<String, String> {
        git::run(Some(&self.repo), args).map(|out| out.trim().to_owned())
    }

    fn commit(&self, file: &str) -> Result<String, String> {
        std::fs::write(self.repo.join(file), file).map_err(|e| e.to_string())?;
        self.git(&["add", "--", file])?;
        self.git(&["commit", "-q", "-m", file])?;
        Ok(git::head(&self.repo))
    }

    /// Everything a plan could have changed: the branch checked out, every ref, the files.
    fn state(&self) -> Result<[String; 3], String> {
        Ok([
            self.git(&["rev-parse", "--symbolic-full-name", "HEAD"])?,
            self.git(&["for-each-ref", "--format=%(refname) %(objectname)"])?,
            self.git(&["status", "--porcelain", "--untracked-files=all"])?,
        ])
    }

    fn has(&self, name: &str) -> bool {
        self.git(&["rev-parse", "--verify", "-q", name]).is_ok()
    }
}

/// Runs `ops` as the application does; how it ended, and how many steps of it are done.
fn run(
    world: &World,
    ops: &[Vec<String>],
    control: Option<&Arc<git::OpControl>>,
) -> (Result<String, String>, usize) {
    let (result, _, stopped) =
        run_steps_counted(&world.repo, ops, OpKind::plain(), None, false, control);
    (result, stopped)
}

/// A ref that moved, or a branch switched to, between building a plan and running it stops the
/// plan before its first step changes anything.
#[test]
fn a_plan_refuses_once_what_it_was_built_on_moved() -> Result<(), String> {
    let main = "refs/heads/main";
    let plans: [fn(&str, &str) -> OperationPlan; 4] = [
        // A rebase of the checked-out branch.
        |head, first| {
            let checked = OperationPlan::default().expect_checkout("refs/heads/main", head);
            checked.git(&["rebase", "--end-of-options", first])
        },
        // The check comes after steps that change something: all are checked before any runs.
        |head, first| {
            let plan = OperationPlan::default().git(&["branch", "made", first]);
            let plan = plan.expect_ref_at("refs/heads/main", head);
            plan.git(&["reset", "--keep", first])
        },
        // What undoes a failed push of a rewrite.
        |head, first| OperationPlan::default().reset_checked_out("refs/heads/main", head, first),
        // An optional step runs no more than a required one.
        |head, first| {
            let plan = OperationPlan::default().try_git(&["branch", "made", first], "not made");
            plan.expect_checkout("refs/heads/main", head)
        },
    ];
    for (at, plan) in plans.into_iter().enumerate() {
        let world = world()?;
        let (head, first) = (git::head(&world.repo), world.git(&["rev-parse", "other"])?);
        let ops = plan(&head, &first).encode();
        world.commit("made meanwhile")?;
        let before = world.state()?;
        let (result, stopped) = run(&world, &ops, None);
        assert!(result.is_err(), "plan {at}: {result:?}");
        assert_eq!((world.state()?, stopped), (before, 0), "plan {at}");
        // Back where it was, the same plan runs: nothing else was in its way.
        world.git(&["reset", "-q", "--hard", &head])?;
        let (result, stopped) = run(&world, &ops, None);
        assert!(result.is_ok(), "plan {at}: {result:?}");
        assert_eq!(stopped, ops.len(), "plan {at}");
    }
    // The same commit on another branch is another branch.
    let world = world()?;
    let head = git::head(&world.repo);
    let amend = OperationPlan::default()
        .expect_checkout(main, &head)
        .git(&["commit", "-q", "--amend", "--allow-empty", "-m", "amended"])
        .encode();
    world.git(&["checkout", "-q", "-b", "same-commit"])?;
    let before = world.state()?;
    assert!(run(&world, &amend, None).0.is_err());
    assert_eq!(world.state()?, before);
    world.git(&["checkout", "-q", "main"])?;
    assert!(run(&world, &amend, None).0.is_ok());
    assert_ne!(git::head(&world.repo), head);
    Ok(())
}

/// A check of what another worktree has checked out asks that worktree, not the one the plan
/// runs in.
#[test]
fn a_check_in_a_linked_worktree_asks_that_worktree() -> Result<(), String> {
    let world = world()?;
    let linked = world.repo.with_file_name("linked wörktree");
    let folder = linked.to_str().ok_or("folder")?;
    world.git(&["worktree", "add", "-q", folder, "other"])?;
    let onto = git::head(&world.repo);
    let ops = OperationPlan::default()
        .expect_symref("HEAD", "refs/heads/main")
        .expect_symref_in(folder, "HEAD", "refs/heads/other")
        .git(&["-C", folder, "reset", "-q", "--keep", &onto])
        .encode();
    git::run(Some(&linked), &["checkout", "-q", "--detach"])?;
    let before = world.state()?;
    let (result, stopped) = run(&world, &ops, None);
    assert!(result.is_err() && stopped == 0, "{result:?}");
    assert_eq!(world.state()?, before);
    git::run(Some(&linked), &["checkout", "-q", "other"])?;
    let (result, stopped) = run(&world, &ops, None);
    assert_eq!((result.is_ok(), stopped), (true, ops.len()), "{result:?}");
    assert_eq!(world.git(&["rev-parse", "other"])?, onto);
    Ok(())
}

/// A step that may fail says so beside required ones that all ran; a required one that fails
/// stops the plan where it is, whatever was tried before it.
#[test]
fn a_failed_optional_step_is_told_and_a_failed_required_one_stops() -> Result<(), String> {
    let world = world()?;
    let head = git::head(&world.repo);
    let start = |then: &str| {
        OperationPlan::default()
            .expect_ref_at("HEAD", &head)
            .try_git(&["fetch", "nowhere", "main"], "couldn't fetch nowhere")
            .git(&["branch", "work", "other"])
            .git(&["branch", then, "other"])
            .git(&["tag", "after"])
            .encode()
    };
    let (result, stopped) = run(&world, &start("more"), None);
    let told = result.as_deref().ok().and_then(tried_note);
    assert!(
        told.is_some_and(|note| note.starts_with("couldn't fetch nowhere (")),
        "{result:?}"
    );
    assert_eq!(stopped, 5);
    assert!(world.has("refs/heads/more") && world.has("refs/tags/after"));
    world.git(&["branch", "-D", "work", "more"])?;
    world.git(&["tag", "-d", "after"])?;
    // `other` exists already.
    let mut ops = start("other");
    let (result, stopped) = run(&world, &ops, None);
    assert!(result.is_err_and(|e| e.contains("other")));
    assert_eq!(stopped, 3);
    assert!(world.has("refs/heads/work") && !world.has("refs/tags/after"));
    // Going on from there tries nothing again, and keeps the check.
    retain_unfinished(&mut ops, stopped);
    assert_eq!(ops, [&start("other")[..1], &start("other")[3..]].concat());
    Ok(())
}

#[cfg(unix)]
mod stopped_midway {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    fn script(path: &Path, text: &str) -> Result<String, String> {
        std::fs::write(path, format!("#!/bin/sh\n{text}\n")).map_err(|e| e.to_string())?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    }

    /// Runs `ops`, cancels them once `started` is there, then lets a hook waiting for `go` end.
    fn cancel_once(
        world: &World,
        ops: &[Vec<String>],
        started: &Path,
        go: &Path,
    ) -> Result<(Result<String, String>, usize), String> {
        let control = git::OpControl::new(|| {});
        std::thread::scope(|scope| {
            let running = scope.spawn(|| run(world, ops, Some(&control)));
            let since = Instant::now();
            while !started.exists() && !running.is_finished() && since.elapsed().as_secs() < 20 {
                std::thread::sleep(Duration::from_millis(5));
            }
            control.cancel();
            std::fs::write(go, "").map_err(|e| e.to_string())?;
            running.join().map_err(|_| "the plan panicked".to_owned())
        })
    }

    /// Canceled while a step that can't be stopped runs: that one ends, the queued ones after it
    /// never start.
    #[test]
    fn a_cancel_between_steps_runs_no_queued_one() -> Result<(), String> {
        let world = world()?;
        let dir = world.repo.with_file_name("signals");
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let (started, go) = (dir.join("started"), dir.join("go"));
        let hook = format!(
            ": > '{}'\nwhile [ ! -e '{}' ]; do sleep 0.02; done",
            started.display(),
            go.display()
        );
        script(&world.repo.join(".git/hooks/post-checkout"), &hook)?;
        let head = git::head(&world.repo);
        let ops = OperationPlan::default()
            .expect_checkout("refs/heads/main", &head)
            .git(&["tag", "one"])
            .git(&["checkout", "-q", "-b", "two"])
            .git(&["tag", "three"])
            .try_git(&["tag", "four"], "no tag")
            .encode();
        let (result, stopped) = cancel_once(&world, &ops, &started, &go)?;
        assert_eq!(result, Err(git::CANCELLED.to_owned()));
        assert_eq!(stopped, 4, "two checks and two steps are done");
        assert!(world.has("refs/tags/one") && world.has("refs/heads/two"));
        assert!(!world.has("refs/tags/three") && !world.has("refs/tags/four"));
        Ok(())
    }

    /// Canceled in the middle of a transfer: it is stopped, counts as not done, and nothing after
    /// it starts.
    #[test]
    fn a_cancel_during_a_step_stops_there() -> Result<(), String> {
        let world = world()?;
        let dir = world.repo.with_file_name("signals");
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let started = dir.join("started");
        let hang = format!(": > '{}'\nexec sleep 60", started.display());
        let ssh = script(&dir.join("hang.sh"), &hang)?;
        world.git(&["config", "core.sshCommand", &format!("'{ssh}'")])?;
        let ops = OperationPlan::default()
            .git(&["tag", "one"])
            .git(&["fetch", "ssh://example.invalid/r.git"])
            .git(&["tag", "three"])
            .encode();
        let (result, stopped) = cancel_once(&world, &ops, &started, &dir.join("go"))?;
        assert!(result.is_err_and(|e| e.starts_with(git::CANCELLED)));
        assert_eq!(stopped, 1);
        assert!(world.has("refs/tags/one") && !world.has("refs/tags/three"));
        Ok(())
    }

    /// Signed out at the third step: the retry starts there, does not make the tag again (which
    /// would fail), and still refuses if a ref the plan was built on moved since.
    #[test]
    fn a_sign_in_retry_goes_on_at_the_step_that_failed() -> Result<(), String> {
        let world = world()?;
        let server = world.repo.with_file_name("server.git");
        let url = server.to_str().ok_or("server")?.to_owned();
        world.git(&["clone", "-q", "--bare", ".", &url])?;
        world.git(&["remote", "add", "origin", &url])?;
        // Refuses until signed in, as a server's side of the fetch says it.
        let signed_in = world.repo.with_file_name("signed in");
        let refuse = format!(
            "if [ ! -e '{}' ]; then\n  echo \"fatal: Authentication failed for \
             'https://fixture.invalid/r.git/'\" >&2\n  exit 128\nfi\nexec git-upload-pack \"$@\"",
            signed_in.display()
        );
        let upload = script(&world.repo.with_file_name("upload-pack"), &refuse)?;
        world.git(&["config", "remote.origin.uploadpack", &upload])?;
        let head = git::head(&world.repo);
        let ops = OperationPlan::default()
            .expect_ref_at("refs/heads/main", &head)
            .git(&["tag", "made-once"])
            .git(&["fetch", "-q", "origin"])
            .git(&["tag", "after", "refs/remotes/origin/main"])
            .encode();
        let (result, stopped) = run(&world, &ops, None);
        assert!(
            result.as_ref().is_err_and(|e| git::is_auth_error(e)),
            "{result:?}"
        );
        assert_eq!(stopped, 2);
        let mut retry = ops.clone();
        retain_unfinished(&mut retry, stopped);
        assert_eq!(retry, [&ops[..1], &ops[2..]].concat());
        std::fs::write(&signed_in, "").map_err(|e| e.to_string())?;
        // Moved between the failure and the sign-in.
        world.commit("meanwhile")?;
        let before = world.state()?;
        assert!(run(&world, &retry, None).0.is_err());
        assert_eq!(world.state()?, before);
        world.git(&["reset", "-q", "--hard", &head])?;
        let (result, stopped) = run(&world, &retry, None);
        assert_eq!((result.is_ok(), stopped), (true, retry.len()), "{result:?}");
        assert_eq!(world.git(&["rev-parse", "after"])?, head);
        Ok(())
    }
}
