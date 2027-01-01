//! What is typed outlives what goes wrong: a window left while its save runs, a job that never
//! ran, a context too large to keep, a branch that isn't the same any more.

use super::tab_tests::{read_in, settle};
use super::writes_tests::Fixture;
use super::{TaskAct, now, refname, store};
use crate::repo::Action;
use crate::repo::messages::record_rejected_jobs;

impl Fixture {
    fn start(&mut self, what: TaskAct) {
        self.tab.apply(Action::TaskContext(what), &self.ctx);
    }

    fn settled(&mut self) -> Result<(), String> {
        settle(&mut self.tab, &self.ctx, |t| !t.task_context.busy())
    }

    fn notes(&self) -> Result<Vec<String>, String> {
        let window = self.tab.task_context.window.as_ref().ok_or("not open")?;
        let notes = super::leftovers::notes(window).into_iter();
        Ok(notes.map(|(text, _)| text).collect())
    }
}

#[test]
fn a_window_closed_while_its_save_is_refused_comes_back() -> Result<(), String> {
    let mut f = Fixture::new("task left closed")?;
    f.open("a")?;
    f.type_step("typed")?;
    f.elsewhere("a", "elsewhere")?;
    f.start(TaskAct::Save);
    f.start(TaskAct::Close);
    assert!(f.tab.task_context.window.is_none());
    settle(&mut f.tab, &f.ctx, read_in)?;
    let (branch, typed, said, failed) = f.window()?;
    assert_eq!((branch, typed, failed), ("a", "typed", true));
    assert!(said.contains("elsewhere"), "{said}");
    // Saved now, it stays closed.
    f.start(TaskAct::Save);
    f.start(TaskAct::Close);
    f.settled()?;
    assert!(f.tab.task_context.window.is_none() && f.tab.task_context.left.is_empty());
    assert_eq!(f.step("a")?.as_deref(), Some("typed"));
    Ok(())
}

/// Typed back to what was saved before, the fields differ from what is being saved.
#[test]
fn escape_during_a_save_keeps_what_was_typed_since() -> Result<(), String> {
    let mut f = Fixture::new("task left escape")?;
    f.elsewhere("a", "before")?;
    f.open("a")?;
    f.type_step("saved")?;
    f.start(TaskAct::Save);
    f.type_step("before")?;
    let mut acts = Vec::new();
    assert!(f.tab.escape_task_context(&mut acts));
    assert!(acts.is_empty());
    settle(&mut f.tab, &f.ctx, read_in)?;
    assert_eq!(f.window()?.1, "before");
    assert_eq!(f.step("a")?.as_deref(), Some("saved"));
    Ok(())
}

#[test]
fn what_a_refused_save_held_waits_while_another_branch_is_open() -> Result<(), String> {
    let mut f = Fixture::new("task left other")?;
    f.open("a")?;
    f.type_step("typed")?;
    f.elsewhere("a", "elsewhere")?;
    f.start(TaskAct::Save);
    f.start(TaskAct::Open(Some("b".to_owned())));
    f.settled()?;
    let (branch, _, said, failed) = f.window()?;
    assert!(branch == "b" && failed && said.contains("typed for a"));
    // It is there again once that window is closed.
    f.start(TaskAct::Close);
    assert_eq!((f.window()?.0, f.window()?.1), ("a", "typed"));
    assert!(f.tab.task_context.left.is_empty());
    Ok(())
}

#[test]
fn a_job_that_never_ran_lets_the_window_go() -> Result<(), String> {
    let mut f = Fixture::new("task left rejected")?;
    f.open("a")?;
    f.type_step("typed")?;
    for what in [TaskAct::Save, TaskAct::Refresh] {
        let ((), jobs) = record_rejected_jobs(|| f.start(what));
        assert_eq!(jobs.len(), 1);
        assert!(f.tab.task_context.busy());
        for job in jobs {
            f.tab.handle(job(), &f.ctx);
        }
        // The save reads again after it.
        f.settled()?;
        assert_eq!(f.window()?.1, "typed");
    }
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("a")?.as_deref(), Some("typed"));
    Ok(())
}

#[test]
fn a_context_too_large_to_be_read_again_is_not_saved() -> Result<(), String> {
    let mut f = Fixture::new("task left large")?;
    f.elsewhere("a", "small")?;
    f.open("a")?;
    let large = "x".repeat(256 * 1024);
    f.type_step(&large)?;
    f.act(TaskAct::Save)?;
    let (_, typed, said, failed) = f.window()?;
    assert!(failed && said.contains("too much"), "{said}");
    assert!(typed == large);
    assert_eq!(f.step("a")?.as_deref(), Some("small"));
    Ok(())
}

#[test]
fn what_is_shown_stays_when_the_file_goes_bad() -> Result<(), String> {
    let mut f = Fixture::new("task left damaged")?;
    f.elsewhere("a", "only here now")?;
    f.open("a")?;
    let file = store::file_of(&store::folder(f.repo.path())?, &refname("a"));
    std::fs::write(&file, "{").map_err(|e| e.to_string())?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.window()?.1, "only here now");
    f.act(TaskAct::Save)?;
    assert!(f.window()?.3, "told first");
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("a")?.as_deref(), Some("only here now"));
    Ok(())
}

#[test]
fn text_typed_during_a_removal_stays() -> Result<(), String> {
    let mut f = Fixture::new("task left removal")?;
    f.elsewhere("a", "saved")?;
    f.open("a")?;
    f.start(TaskAct::Delete);
    f.type_step("typed meanwhile")?;
    settle(&mut f.tab, &f.ctx, read_in)?;
    assert_eq!(f.window()?.1, "typed meanwhile");
    assert_eq!(f.step("a")?, None);
    Ok(())
}

#[test]
fn the_window_says_what_became_of_its_branch() -> Result<(), String> {
    let mut f = Fixture::new("task left says")?;
    f.open("a")?;
    f.repo.git(&["branch", "-m", "a", "renamed"])?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.window()?.0, "renamed");
    assert!(f.notes()?[0].contains("it was called a"), "{:?}", f.notes());
    // Another context than the one typed over is announced, not only refused.
    f.type_step("typed")?;
    f.elsewhere("renamed", "elsewhere")?;
    f.act(TaskAct::Refresh)?;
    assert!(f.notes()?.iter().any(|n| n.contains("Another context")));
    f.open("b")?;
    f.repo.git(&["branch", "-D", "b"])?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.notes()?, ["The branch no longer exists."]);
    Ok(())
}

#[test]
fn a_context_kept_back_by_another_comes_in_once_that_is_removed() -> Result<(), String> {
    let mut f = Fixture::new("task left waits")?;
    f.elsewhere("a", "of this branch")?;
    f.elsewhere("b", "of the deleted one")?;
    f.repo.git(&["branch", "-D", "b"])?;
    f.repo.git(&["branch", "-m", "a", "b"])?;
    f.open("b")?;
    assert!(f.notes()?[0].contains("was called a"), "{:?}", f.notes());
    f.act(TaskAct::Delete)?;
    assert_eq!(f.window()?.1, "of this branch");
    Ok(())
}

#[test]
fn a_new_branch_of_the_name_is_not_taken_for_the_old_when_renames_are_unknown() -> Result<(), String>
{
    let mut f = Fixture::new("task left reused")?;
    f.open("a")?;
    f.type_step("of the first")?;
    f.repo.git(&["branch", "-m", "a", "first"])?;
    let broken = f.repo.path().join(".git/refs/heads/broken");
    std::fs::write(&broken, format!("{}\n", "1".repeat(40))).map_err(|e| e.to_string())?;
    let window = f.tab.task_context.window.as_mut().ok_or("not open")?;
    window.since = now() - 60;
    f.repo.git(&["branch", "a"])?;
    f.act(TaskAct::Save)?;
    assert!(f.window()?.3);
    assert_eq!(f.step("a")?, None);
    Ok(())
}

#[test]
fn the_switchers_list_follows_a_rename_and_then_rests() -> Result<(), String> {
    let mut f = Fixture::new("task left index")?;
    f.elsewhere("a", "inspect")?;
    f.elsewhere("b", "left over")?;
    f.repo.git(&["branch", "-m", "a", "renamed"])?;
    f.repo.git(&["branch", "-D", "b"])?;
    let linked = std::env::temp_dir().join(format!("gitcraft task index {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&linked);
    let path = linked.to_string_lossy().into_owned();
    f.repo
        .git(&["worktree", "add", "-q", "-b", "other", &path])?;
    f.tab.reload(&f.ctx);
    settle(&mut f.tab, &f.ctx, |t| {
        t.worktrees.len() == 2 && t.refs.local.iter().any(|b| b.name == "renamed")
    })?;
    f.tab.task_context.index_read = None;
    f.tab.refresh_task_index(&f.ctx);
    let there = |t: &crate::repo::RepoTab| t.task_next_step("renamed").is_some();
    settle(&mut f.tab, &f.ctx, there)?;
    assert_eq!(f.tab.task_next_step("a"), None);
    let settled = f.tab.task_context.index_settled.clone();
    let (_, names) = settled.ok_or("the leftover isn't noted")?;
    assert!(names.contains(&refname("b")) && names.contains(&refname("renamed")));
    f.repo.git(&["worktree", "remove", "--force", &path])?;
    Ok(())
}

#[test]
fn a_deleted_branch_takes_nothing_over() -> Result<(), String> {
    let mut f = Fixture::new("task left dead")?;
    f.elsewhere("b", "left over")?;
    f.repo.git(&["branch", "-D", "b"])?;
    f.open("a")?;
    f.repo.git(&["branch", "-D", "a"])?;
    f.act(TaskAct::Adopt(refname("b")))?;
    assert!(f.window()?.3);
    assert_eq!(f.step("a")?, None);
    assert_eq!(f.step("b")?.as_deref(), Some("left over"));
    Ok(())
}

#[test]
fn every_unreadable_context_is_counted() -> Result<(), String> {
    let mut f = Fixture::new("task left unreadable")?;
    let folder = store::folder(f.repo.path())?;
    for branch in ["a", "b"] {
        f.elsewhere(branch, "soon damaged")?;
        let file = store::file_of(&folder, &refname(branch));
        std::fs::write(file, "{").map_err(|e| e.to_string())?;
    }
    f.open("a")?;
    let notes = f.notes()?;
    assert!(notes[0].starts_with("1 saved context "), "{notes:?}");
    Ok(())
}
