//! Writing while the context changed elsewhere: another window, a terminal or an agent.

use super::tab_tests::{act, settle};
use super::{TaskAct, now, refname, store};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

pub(super) struct Fixture {
    pub repo: TestRepo,
    pub ctx: egui::Context,
    pub tab: RepoTab,
}

impl Fixture {
    /// A repository with the branches `a` and `b`, open in a tab.
    pub fn new(name: &str) -> Result<Fixture, String> {
        let repo = TestRepo::new(name)?;
        repo.git(&["branch", "a"])?;
        repo.git(&["branch", "b"])?;
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
        settle(&mut tab, &ctx, |t| !t.opening())?;
        Ok(Fixture { repo, ctx, tab })
    }

    pub fn act(&mut self, what: TaskAct) -> Result<(), String> {
        act(&mut self.tab, what, &self.ctx)
    }

    pub fn open(&mut self, branch: &str) -> Result<(), String> {
        self.act(TaskAct::Open(Some(branch.to_owned())))
    }

    pub fn type_step(&mut self, step: &str) -> Result<(), String> {
        let window = self.tab.task_context.window.as_mut().ok_or("not open")?;
        window.draft.next_step = step.to_owned();
        Ok(())
    }

    /// Saves `step` for `branch` as another window would.
    pub fn elsewhere(&self, branch: &str, step: &str) -> Result<(), String> {
        let task = store::Task {
            next_step: step.to_owned(),
            ..Default::default()
        };
        let folder = store::folder(self.repo.path())?;
        store::save(
            &folder,
            &refname(branch),
            None,
            self.repo.path(),
            task,
            now(),
        )
        .map(drop)
    }

    pub fn step(&self, branch: &str) -> Result<Option<String>, String> {
        store::load(&store::folder(self.repo.path())?, &refname(branch))
            .map(|saved| saved.map(|s| s.task.next_step))
            .map_err(|p| format!("{p:?}"))
    }

    /// The window's branch, what is typed, and what it said last with whether that failed.
    pub fn window(&self) -> Result<(&str, &str, &str, bool), String> {
        let window = self.tab.task_context.window.as_ref().ok_or("not open")?;
        let (said, failed) = window.said.as_ref().map_or(("", false), |(s, f)| (s, *f));
        Ok((&window.branch, &window.draft.next_step, said, failed))
    }
}

#[test]
fn a_save_replaces_only_what_the_user_was_shown() -> Result<(), String> {
    let mut f = Fixture::new("task write shown")?;
    f.open("b")?;
    f.type_step("typed")?;
    // The context of `a` comes to `b` with a rename over it.
    f.elsewhere("a", "came along")?;
    f.repo.git(&["branch", "-M", "a", "b"])?;
    f.act(TaskAct::Save)?;
    let (branch, typed, said, failed) = f.window()?;
    assert_eq!((branch, typed, failed), ("b", "typed", true));
    assert!(said.contains("came along"), "{said}");
    assert_eq!(f.step("b")?.as_deref(), Some("came along"));
    // Told what is there, the user may replace it.
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("b")?.as_deref(), Some("typed"));
    assert!(!f.window()?.3);
    Ok(())
}

#[test]
fn checking_again_does_not_make_a_change_elsewhere_replaceable_unseen() -> Result<(), String> {
    let mut f = Fixture::new("task write refresh")?;
    f.open("a")?;
    f.type_step("typed")?;
    f.elsewhere("a", "elsewhere")?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.window()?.1, "typed");
    f.act(TaskAct::Save)?;
    assert!(f.window()?.3);
    assert_eq!(f.step("a")?.as_deref(), Some("elsewhere"));
    // Removing asks for the same.
    f.open("a")?;
    assert_eq!(f.window()?.1, "elsewhere");
    f.elsewhere("a", "later")?;
    f.act(TaskAct::Delete)?;
    assert!(f.window()?.3);
    assert_eq!(f.step("a")?.as_deref(), Some("later"));
    Ok(())
}

#[test]
fn a_save_goes_to_the_renamed_branch_not_a_new_one_of_its_name() -> Result<(), String> {
    let mut f = Fixture::new("task write reused")?;
    f.open("a")?;
    f.type_step("of the first")?;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    f.repo.git(&["branch", "-m", "a", "first"])?;
    f.repo.git(&["branch", "a"])?;
    f.act(TaskAct::Save)?;
    assert_eq!(f.window()?.0, "first");
    assert_eq!(f.step("first")?.as_deref(), Some("of the first"));
    assert_eq!(f.step("a")?, None);
    Ok(())
}

#[test]
fn a_context_that_arrives_after_a_removal_is_shown_not_deleted() -> Result<(), String> {
    let mut f = Fixture::new("task write arrives")?;
    f.elsewhere("a", "waiting")?;
    f.repo.git(&["branch", "-D", "b"])?;
    f.repo.git(&["branch", "-m", "a", "b"])?;
    f.elsewhere("b", "in the way")?;
    f.open("b")?;
    assert_eq!(f.window()?.1, "in the way");
    f.act(TaskAct::Delete)?;
    assert_eq!(f.window()?.1, "waiting");
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("b")?.as_deref(), Some("waiting"));
    Ok(())
}

#[test]
fn a_damaged_branch_does_not_keep_the_others_from_being_saved() -> Result<(), String> {
    let mut f = Fixture::new("task write damaged")?;
    let broken = f.repo.path().join(".git/refs/heads/broken");
    std::fs::write(&broken, format!("{}\n", "1".repeat(40))).map_err(|e| e.to_string())?;
    f.open("a")?;
    let window = f.tab.task_context.window.as_ref().ok_or("not open")?;
    let notes = super::leftovers::notes(window);
    assert!(notes[0].0.contains("Couldn't tell"), "{notes:?}");
    f.type_step("typed")?;
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("a")?.as_deref(), Some("typed"));
    // One that isn't there may have been renamed: nothing is filed under the old name.
    f.repo.git(&["update-ref", "-d", "refs/heads/a"])?;
    f.type_step("more")?;
    f.act(TaskAct::Save)?;
    assert!(f.window()?.3);
    assert_eq!(f.step("a")?.as_deref(), Some("typed"));
    f.tab.apply(Action::TaskContext(TaskAct::Close), &f.ctx);
    Ok(())
}

#[test]
fn what_is_typed_while_a_context_is_taken_over_does_not_replace_it_unseen() -> Result<(), String> {
    let mut f = Fixture::new("task write adopt")?;
    f.elsewhere("b", "left over")?;
    f.repo.git(&["branch", "-D", "b"])?;
    f.open("a")?;
    f.tab
        .apply(Action::TaskContext(TaskAct::Adopt(refname("b"))), &f.ctx);
    f.type_step("typed meanwhile")?;
    settle(&mut f.tab, &f.ctx, super::tab_tests::read_in)?;
    assert_eq!(f.window()?.1, "typed meanwhile");
    f.act(TaskAct::Save)?;
    let (_, _, said, failed) = f.window()?;
    assert!(failed && said.contains("left over"), "{said}");
    assert_eq!(f.step("a")?.as_deref(), Some("left over"));
    Ok(())
}

#[test]
fn a_refusal_shows_all_that_is_there_instead() -> Result<(), String> {
    let mut f = Fixture::new("task write whole")?;
    let task = store::Task {
        commands: vec!["cargo test header".to_owned()],
        ..Default::default()
    };
    let folder = store::folder(f.repo.path())?;
    f.open("a")?;
    f.type_step("typed")?;
    store::save(&folder, &refname("a"), None, f.repo.path(), task, now())?;
    f.act(TaskAct::Save)?;
    assert!(f.window()?.2.contains("cargo test header"));
    // With nothing typed, the fields show it.
    f.open("a")?;
    f.elsewhere("a", "later")?;
    f.act(TaskAct::Delete)?;
    assert_eq!((f.window()?.1, f.window()?.3), ("later", true));
    f.act(TaskAct::Delete)?;
    assert_eq!(f.step("a")?, None);
    Ok(())
}

#[test]
fn a_context_removed_elsewhere_can_be_saved_again_from_the_window() -> Result<(), String> {
    let mut f = Fixture::new("task write last copy")?;
    f.elsewhere("a", "only here now")?;
    f.open("a")?;
    let folder = store::folder(f.repo.path())?;
    store::delete(&folder, &refname("a"))?;
    f.act(TaskAct::Save)?;
    assert!(f.window()?.3);
    assert_eq!(f.window()?.1, "only here now");
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("a")?.as_deref(), Some("only here now"));
    Ok(())
}
