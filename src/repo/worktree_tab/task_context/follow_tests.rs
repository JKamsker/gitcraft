//! Contexts that follow a renamed branch, and those whose branch is gone, on real repositories.

use std::path::PathBuf;

use super::follow::{self, Followed};
use super::held::hold;
use super::store::{self, Saved, Task};
use super::{now, refname};
use crate::git::stack::test_repo::TestRepo;

struct Fixture {
    repo: TestRepo,
    folder: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Result<Fixture, String> {
        let repo = TestRepo::new(name)?;
        let folder = store::folder(repo.path())?;
        Ok(Fixture { repo, folder })
    }

    /// Saves a context with `step` for `branch`, `ago` seconds ago.
    fn save(&self, branch: &str, step: &str, ago: i64) -> Result<(), String> {
        let task = Task {
            next_step: step.to_owned(),
            ..Task::default()
        };
        let (name, at) = (refname(branch), now() - ago);
        store::save(&self.folder, &name, None, self.repo.path(), task, at).map(drop)
    }

    fn step(&self, branch: &str) -> Result<Option<String>, String> {
        store::load(&self.folder, &refname(branch))
            .map(|saved| saved.map(|s| s.task.next_step))
            .map_err(|p| format!("{p:?}"))
    }

    /// Follows, asked for `branch`, known by that name for ten minutes.
    fn follow(&self, branch: &str) -> Result<Followed, String> {
        self.follow_since(branch, 600)
    }

    fn follow_since(&self, branch: &str, ago: i64) -> Result<Followed, String> {
        let held = hold(&self.folder)?;
        let (name, since) = (refname(branch), now() - ago);
        follow::follow(self.repo.path(), &self.folder, &name, since, &held)
    }

    /// Makes `branch`, as if an hour ago.
    fn branch(&self, branch: &str) -> Result<(), String> {
        self.git(&["branch", branch])?;
        self.age(branch, 3600)
    }

    /// Dates what the reflog of `branch` holds `ago` seconds ago.
    fn age(&self, branch: &str, ago: i64) -> Result<(), String> {
        let log = self.repo.path().join(".git/logs/refs/heads").join(branch);
        let text = std::fs::read_to_string(&log).map_err(|e| e.to_string())?;
        let mut aged = String::new();
        for line in text.lines() {
            let (who, rest) = line.split_once("> ").ok_or("no identity")?;
            let (_, rest) = rest.split_once(' ').ok_or("no time")?;
            aged.push_str(&format!("{who}> {} {rest}\n", now() - ago));
        }
        std::fs::write(&log, aged).map_err(|e| e.to_string())
    }

    /// Dates the renames in the reflog of `branch` 30 seconds ago.
    fn age_renames(&self, branch: &str) -> Result<(), String> {
        let log = self.repo.path().join(".git/logs/refs/heads").join(branch);
        let created = std::fs::read_to_string(&log).map_err(|e| e.to_string())?;
        let created = created.lines().next().ok_or("no entry")?.to_owned();
        self.age(branch, 30)?;
        let aged = std::fs::read_to_string(&log).map_err(|e| e.to_string())?;
        let rest: Vec<&str> = aged.lines().skip(1).collect();
        std::fs::write(&log, format!("{created}\n{}\n", rest.join("\n"))).map_err(|e| e.to_string())
    }

    fn git(&self, args: &[&str]) -> Result<(), String> {
        self.repo.git(args).map(drop)
    }
}

fn names(leftovers: &[Saved]) -> Vec<&str> {
    leftovers.iter().map(|s| s.refname.as_str()).collect()
}

#[test]
fn a_context_follows_its_branch_through_renames_and_back() -> Result<(), String> {
    let f = Fixture::new("task follow")?;
    f.branch("old")?;
    f.save("old", "inspect", 60)?;
    f.git(&["branch", "-m", "old", "mid"])?;
    f.git(&["branch", "-m", "mid", "topic/new"])?;
    f.age_renames("topic/new")?;
    let followed = f.follow("old")?;
    assert_eq!(followed.name, refname("topic/new"));
    assert_eq!(followed.moved, [(refname("old"), refname("topic/new"))]);
    assert!(followed.leftovers.is_empty(), "{followed:?}");
    assert_eq!(f.step("topic/new")?.as_deref(), Some("inspect"));
    assert_eq!(f.step("old")?, None);
    // Settled: nothing more moves, whichever branch is asked for.
    assert_eq!(f.follow("main")?.moved, []);
    // The rename undone.
    f.git(&["branch", "-m", "topic/new", "old"])?;
    assert_eq!(f.follow("main")?.moved.len(), 1);
    assert_eq!(f.step("old")?.as_deref(), Some("inspect"));
    assert_eq!(f.follow("old")?.moved, []);
    Ok(())
}

#[test]
fn a_new_branch_of_the_old_name_does_not_keep_the_context() -> Result<(), String> {
    let f = Fixture::new("task follow reused")?;
    f.branch("old")?;
    f.save("old", "first", 60)?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.git(&["branch", "old"])?;
    assert_eq!(
        f.follow_since("old", 0)?.name,
        refname("old"),
        "the new one"
    );
    assert_eq!(f.follow("old")?.name, refname("new"), "the one of before");
    assert_eq!(f.step("new")?.as_deref(), Some("first"));
    assert_eq!(f.step("old")?, None);
    // Saved after the rename, it is the new branch's own.
    f.save("old", "second", 0)?;
    assert_eq!(f.follow("old")?.moved, []);
    assert_eq!(f.step("old")?.as_deref(), Some("second"));
    Ok(())
}

#[test]
fn a_copy_of_the_renamed_branch_is_not_taken_for_it() -> Result<(), String> {
    let f = Fixture::new("task follow copy")?;
    f.branch("old")?;
    f.save("old", "inspect", 60)?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.git(&["branch", "-c", "new", "a-copy"])?;
    f.follow("main")?;
    assert_eq!(f.step("new")?.as_deref(), Some("inspect"));
    assert_eq!(f.step("a-copy")?, None);
    Ok(())
}

#[test]
fn a_context_never_replaces_the_one_at_the_new_name() -> Result<(), String> {
    let f = Fixture::new("task follow occupied")?;
    f.branch("old")?;
    f.save("old", "from old", 60)?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.save("new", "its own", 0)?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, []);
    assert_eq!(followed.blocked, [(refname("old"), refname("new"))]);
    assert_eq!(names(&followed.leftovers), [refname("old")]);
    assert_eq!(f.step("new")?.as_deref(), Some("its own"));
    assert_eq!(f.step("old")?.as_deref(), Some("from old"));
    // One that can't be read is not replaced either.
    std::fs::write(store::file_of(&f.folder, &refname("new")), "{").map_err(|e| e.to_string())?;
    let followed = f.follow("main")?;
    assert_eq!((followed.moved.len(), followed.unreadable), (0, 1));
    Ok(())
}

#[test]
fn a_move_cut_short_is_finished() -> Result<(), String> {
    let f = Fixture::new("task follow cut")?;
    f.branch("old")?;
    f.save("old", "inspect", 60)?;
    let old = store::file_of(&f.folder, &refname("old"));
    let bytes = std::fs::read(&old).map_err(|e| e.to_string())?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.follow("main")?;
    // As if the old file had not been removed yet.
    std::fs::write(&old, bytes).map_err(|e| e.to_string())?;
    let followed = f.follow("main")?;
    assert!(followed.leftovers.is_empty(), "{followed:?}");
    assert!(!old.exists());
    assert_eq!(f.step("new")?.as_deref(), Some("inspect"));
    Ok(())
}

#[test]
fn the_rest_of_a_takeover_cut_short_is_not_offered_again() -> Result<(), String> {
    let f = Fixture::new("task follow takeover")?;
    f.save("gone", "inspect", 60)?;
    let gone = store::file_of(&f.folder, &refname("gone"));
    let bytes = std::fs::read(&gone).map_err(|e| e.to_string())?;
    let saved = f.follow("main")?.leftovers.remove(0);
    store::rename(&f.folder, &saved, &refname("main"), now())?.ok_or("occupied")?;
    // As if the old file had not been removed yet.
    std::fs::write(&gone, bytes).map_err(|e| e.to_string())?;
    assert_eq!(f.follow("main")?.leftovers, []);
    assert!(!gone.exists());
    assert_eq!(f.step("main")?.as_deref(), Some("inspect"));
    Ok(())
}

#[test]
fn contexts_of_deleted_branches_and_unrecorded_renames_are_left_over() -> Result<(), String> {
    let f = Fixture::new("task follow gone")?;
    f.branch("deleted")?;
    f.save("deleted", "older", 120)?;
    f.git(&["branch", "-D", "deleted"])?;
    // Without a reflog nothing says what the branch became.
    f.git(&["config", "core.logAllRefUpdates", "false"])?;
    f.git(&["branch", "unlogged"])?;
    f.save("unlogged", "newer", 60)?;
    f.git(&["branch", "-m", "unlogged", "elsewhere"])?;
    f.save("main", "here", 60)?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, []);
    assert_eq!(
        names(&followed.leftovers),
        [refname("unlogged"), refname("deleted")]
    );
    assert_eq!(f.step("deleted")?.as_deref(), Some("older"));
    // A branch checked out without a commit is there all the same.
    f.git(&["checkout", "-q", "--orphan", "deleted"])?;
    assert_eq!(names(&f.follow("main")?.leftovers), [refname("unlogged")]);
    Ok(())
}

#[test]
fn a_branch_without_a_context_is_known_by_its_new_name() -> Result<(), String> {
    let f = Fixture::new("task follow name")?;
    f.branch("old")?;
    f.git(&["branch", "-m", "old", "new"])?;
    assert_eq!(f.follow("old")?.name, refname("new"));
    assert_eq!(f.follow("never")?.name, refname("never"));
    Ok(())
}

#[test]
fn a_context_settles_when_two_branches_swap_names() -> Result<(), String> {
    let f = Fixture::new("task follow swap")?;
    f.branch("a")?;
    f.branch("b")?;
    f.save("a", "inspect", 60)?;
    for (from, to) in [("a", "tmp"), ("b", "a"), ("tmp", "b")] {
        f.git(&["branch", "-m", from, to])?;
    }
    // All in one second, a while ago.
    f.age_renames("a")?;
    f.age_renames("b")?;
    assert_eq!(f.follow("main")?.moved, [(refname("a"), refname("b"))]);
    assert_eq!(f.follow("main")?.moved, []);
    assert_eq!(f.step("b")?.as_deref(), Some("inspect"));
    // It still follows the branch it is on now.
    f.git(&["branch", "-m", "b", "c"])?;
    f.follow("main")?;
    assert_eq!(f.step("c")?.as_deref(), Some("inspect"));
    Ok(())
}

#[test]
fn a_branch_deleted_after_a_swap_does_not_leave_its_context_to_the_other() -> Result<(), String> {
    let f = Fixture::new("task follow swap gone")?;
    f.branch("a")?;
    f.branch("b")?;
    f.save("a", "inspect", 60)?;
    for (from, to) in [("a", "tmp"), ("b", "a"), ("tmp", "b")] {
        f.git(&["branch", "-m", from, to])?;
    }
    f.age_renames("a")?;
    f.age_renames("b")?;
    f.follow("main")?;
    f.git(&["branch", "-D", "b"])?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, []);
    assert_eq!(names(&followed.leftovers), [refname("b")]);
    Ok(())
}

#[test]
fn a_reflog_that_does_not_reach_back_to_the_save_moves_nothing() -> Result<(), String> {
    let f = Fixture::new("task follow expired")?;
    f.branch("old")?;
    f.save("old", "inspect", 7200)?;
    f.git(&["branch", "-m", "old", "new"])?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, []);
    assert_eq!(names(&followed.leftovers), [refname("old")]);
    Ok(())
}

#[test]
fn swapped_branches_with_a_context_each_are_reported_not_mixed() -> Result<(), String> {
    let f = Fixture::new("task follow swap both")?;
    f.branch("a")?;
    f.branch("b")?;
    f.save("a", "of a", 60)?;
    f.save("b", "of b", 60)?;
    for (from, to) in [("a", "tmp"), ("b", "a"), ("tmp", "b")] {
        f.git(&["branch", "-m", from, to])?;
    }
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, []);
    assert_eq!(followed.blocked.len(), 2, "{followed:?}");
    assert_eq!(f.step("a")?.as_deref(), Some("of a"));
    assert_eq!(f.step("b")?.as_deref(), Some("of b"));
    Ok(())
}

/// A context saved for `a`, which was then deleted; `remake` makes another `a`, that is renamed
/// to `d`: the context is not of that one.
fn stays_behind(name: &str, remake: &[&[&str]]) -> Result<(), String> {
    let f = Fixture::new(name)?;
    f.branch("a")?;
    f.branch("other")?;
    f.save("a", "inspect", 60)?;
    for args in remake
        .iter()
        .copied()
        .chain([&["branch", "-m", "a", "d"][..]])
    {
        f.git(args)?;
    }
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, [], "{remake:?}");
    assert_eq!(names(&followed.leftovers), [refname("a")]);
    assert_eq!(f.follow("a")?.name, refname("a"));
    Ok(())
}

#[test]
fn another_branch_that_took_the_name_meanwhile_does_not_get_the_context() -> Result<(), String> {
    let deleted: &[&str] = &["branch", "-D", "a"];
    stays_behind("task took 1", &[deleted, &["branch", "-m", "other", "a"]])?;
    stays_behind("task took 2", &[deleted, &["branch", "-c", "other", "a"]])?;
    stays_behind("task took 3", &[deleted, &["branch", "a"]])?;
    // Made without Git saying "Created from".
    let fetched: &[&str] = &["fetch", "-q", ".", "main:a"];
    stays_behind("task took 4", &[deleted, fetched])?;
    let renamed: &[&str] = &["branch", "-m", "a", "b"];
    let gone: &[&str] = &["branch", "-D", "b"];
    let taken: &[&str] = &["branch", "-m", "other", "a"];
    stays_behind("task took 5", &[renamed, gone, taken])
}

#[test]
fn of_two_contexts_of_one_branch_the_latest_goes_along() -> Result<(), String> {
    let f = Fixture::new("task follow latest")?;
    f.branch("a")?;
    f.git(&["branch", "-m", "a", "b"])?;
    f.age_renames("b")?;
    f.save("b", "latest", 10)?;
    // Left under the first name by a version that didn't follow renames.
    f.save("a", "stale", 60)?;
    f.git(&["branch", "-m", "b", "c"])?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved, [(refname("b"), refname("c"))]);
    assert_eq!(followed.blocked, [(refname("a"), refname("c"))]);
    assert_eq!(f.step("c")?.as_deref(), Some("latest"));
    assert_eq!(f.step("a")?.as_deref(), Some("stale"));
    Ok(())
}

#[test]
fn a_context_waits_for_the_one_at_its_new_name_to_move_on() -> Result<(), String> {
    let f = Fixture::new("task follow chain")?;
    f.branch("a")?;
    f.branch("b")?;
    f.save("b", "of b", 60)?;
    // Saved later, so it is looked at first, when `b` is still taken.
    f.save("a", "of a", 40)?;
    f.git(&["branch", "-m", "b", "c"])?;
    f.git(&["branch", "-m", "a", "b"])?;
    let followed = f.follow("main")?;
    assert_eq!(followed.moved.len(), 2, "{followed:?}");
    assert_eq!(followed.blocked, []);
    assert_eq!(f.step("b")?.as_deref(), Some("of a"));
    assert_eq!(f.step("c")?.as_deref(), Some("of b"));
    Ok(())
}

#[test]
fn a_rename_is_found_among_more_branches_than_are_read_at_once() -> Result<(), String> {
    let f = Fixture::new("task follow many")?;
    f.branch("zz-old")?;
    f.save("zz-old", "inspect", 60)?;
    f.git(&["branch", "-m", "zz-old", "zz-new"])?;
    for n in 0..120 {
        f.git(&["branch", &format!("b{n}")])?;
    }
    assert_eq!(f.follow("zz-old")?.name, refname("zz-new"));
    assert_eq!(f.step("zz-new")?.as_deref(), Some("inspect"));
    Ok(())
}

#[test]
fn the_users_grep_settings_do_not_hide_the_renames() -> Result<(), String> {
    let f = Fixture::new("task follow grep")?;
    f.branch("old")?;
    f.save("old", "inspect", 60)?;
    f.git(&["config", "grep.patternType", "fixed"])?;
    f.git(&["config", "log.date", "iso"])?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.follow("main")?;
    assert_eq!(f.step("new")?.as_deref(), Some("inspect"));
    Ok(())
}

#[test]
fn reflogs_that_cannot_be_read_are_an_error_not_an_absence() -> Result<(), String> {
    let f = Fixture::new("task follow broken")?;
    f.branch("old")?;
    f.save("old", "inspect", 60)?;
    f.git(&["branch", "-m", "old", "new"])?;
    let broken = f.repo.path().join(".git/refs/heads/broken");
    std::fs::write(&broken, format!("{}\n", "1".repeat(40))).map_err(|e| e.to_string())?;
    assert!(f.follow("main").is_err());
    assert_eq!(f.step("old")?.as_deref(), Some("inspect"));
    std::fs::remove_file(&broken).map_err(|e| e.to_string())?;
    assert_eq!(f.follow("main")?.moved.len(), 1);
    Ok(())
}

#[test]
fn the_contexts_are_held_by_one_at_a_time() -> Result<(), String> {
    let f = Fixture::new("task held")?;
    let held = hold(&f.folder)?;
    let another = std::fs::File::open(f.folder.join("lock")).map_err(|e| e.to_string())?;
    assert!(
        matches!(another.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
        "other processes aren't kept out"
    );
    let (tell, told) = std::sync::mpsc::channel();
    let folder = f.folder.clone();
    let next = std::thread::spawn(move || {
        let held = hold(&folder).map(drop);
        let _ = tell.send(held);
    });
    let early = told.recv_timeout(std::time::Duration::from_millis(100));
    assert!(early.is_err(), "held twice");
    drop(held);
    told.recv_timeout(std::time::Duration::from_secs(30))
        .map_err(|e| e.to_string())??;
    next.join().map_err(|_| "the thread failed".to_owned())
}
