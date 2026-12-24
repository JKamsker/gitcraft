//! Contexts that follow a renamed branch, and those whose branch is gone, on real repositories.

use std::path::PathBuf;

use super::follow::{self, Followed};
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
    fn follow(&self, branch: &str) -> Followed {
        let (name, since) = (refname(branch), now() - 600);
        follow::follow(self.repo.path(), &self.folder, &name, since)
    }

    /// Makes `branch`, as if an hour ago.
    fn branch(&self, branch: &str) -> Result<(), String> {
        self.git(&["branch", branch])?;
        self.age(branch)
    }

    /// Dates what the reflog of `branch` holds an hour ago.
    fn age(&self, branch: &str) -> Result<(), String> {
        let log = self.repo.path().join(".git/logs/refs/heads").join(branch);
        let text = std::fs::read_to_string(&log).map_err(|e| e.to_string())?;
        let mut aged = String::new();
        for line in text.lines() {
            let (who, rest) = line.split_once("> ").ok_or("no identity")?;
            let (_, rest) = rest.split_once(' ').ok_or("no time")?;
            aged.push_str(&format!("{who}> {} {rest}\n", now() - 3600));
        }
        std::fs::write(&log, aged).map_err(|e| e.to_string())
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
    let followed = f.follow("old");
    assert_eq!(followed.name, refname("topic/new"));
    assert_eq!(followed.moved, [(refname("old"), refname("topic/new"))]);
    assert!(followed.leftovers.is_empty(), "{followed:?}");
    assert_eq!(f.step("topic/new")?.as_deref(), Some("inspect"));
    assert_eq!(f.step("old")?, None);
    // Settled: nothing more moves, whichever branch is asked for.
    assert_eq!(f.follow("main").moved, []);
    // The rename undone.
    f.git(&["branch", "-m", "topic/new", "old"])?;
    assert_eq!(f.follow("main").moved.len(), 1);
    assert_eq!(f.step("old")?.as_deref(), Some("inspect"));
    assert_eq!(f.follow("old").moved, []);
    Ok(())
}

#[test]
fn a_new_branch_of_the_old_name_does_not_keep_the_context() -> Result<(), String> {
    let f = Fixture::new("task follow reused")?;
    f.branch("old")?;
    f.save("old", "first", 60)?;
    f.git(&["branch", "-m", "old", "new"])?;
    f.git(&["branch", "old"])?;
    let followed = f.follow("old");
    assert_eq!(followed.name, refname("old"), "asked for the new branch");
    assert_eq!(f.step("new")?.as_deref(), Some("first"));
    assert_eq!(f.step("old")?, None);
    // Saved after the rename, it is the new branch's own.
    f.save("old", "second", 0)?;
    assert_eq!(f.follow("old").moved, []);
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
    f.follow("main");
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
    let followed = f.follow("main");
    assert_eq!(followed.moved, []);
    assert_eq!(names(&followed.leftovers), [refname("old")]);
    assert_eq!(f.step("new")?.as_deref(), Some("its own"));
    assert_eq!(f.step("old")?.as_deref(), Some("from old"));
    // One that can't be read is not replaced either.
    std::fs::write(store::file_of(&f.folder, &refname("new")), "{").map_err(|e| e.to_string())?;
    assert_eq!(f.follow("main").moved, []);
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
    f.follow("main");
    // As if the old file had not been removed yet.
    std::fs::write(&old, bytes).map_err(|e| e.to_string())?;
    let followed = f.follow("main");
    assert!(followed.leftovers.is_empty(), "{followed:?}");
    assert!(!old.exists());
    assert_eq!(f.step("new")?.as_deref(), Some("inspect"));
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
    let followed = f.follow("main");
    assert_eq!(followed.moved, []);
    assert_eq!(
        names(&followed.leftovers),
        [refname("unlogged"), refname("deleted")]
    );
    assert_eq!(f.step("deleted")?.as_deref(), Some("older"));
    // A branch checked out without a commit is there all the same.
    f.git(&["checkout", "-q", "--orphan", "deleted"])?;
    assert_eq!(names(&f.follow("main").leftovers), [refname("unlogged")]);
    Ok(())
}

#[test]
fn a_branch_without_a_context_is_known_by_its_new_name() -> Result<(), String> {
    let f = Fixture::new("task follow name")?;
    f.branch("old")?;
    f.git(&["branch", "-m", "old", "new"])?;
    assert_eq!(f.follow("old").name, refname("new"));
    assert_eq!(f.follow("never").name, refname("never"));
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
    assert_eq!(f.follow("main").moved, [(refname("a"), refname("b"))]);
    assert_eq!(f.follow("main").moved, []);
    assert_eq!(f.step("b")?.as_deref(), Some("inspect"));
    // It still follows the branch it is on now (once a second went by since the swap).
    f.age("a")?;
    f.git(&["branch", "-m", "b", "c"])?;
    f.follow("main");
    assert_eq!(f.step("c")?.as_deref(), Some("inspect"));
    Ok(())
}
