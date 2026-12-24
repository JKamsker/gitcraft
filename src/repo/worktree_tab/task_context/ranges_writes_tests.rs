//! Pinned ranges in a context that follows its branch, is taken over, or changed elsewhere.

use super::ranges::Range;
use super::store::{self, Task};
use super::writes_tests::Fixture;
use super::{TaskAct, Window, now, refname};

impl Fixture {
    fn at(&mut self) -> Result<&mut Window, String> {
        self.tab.task_context.window.as_mut().ok_or("closed".into())
    }

    /// The ranges saved for `branch`.
    fn ranges(&self, branch: &str) -> Result<Vec<Range>, String> {
        store::load(&store::folder(self.repo.path())?, &refname(branch))
            .map(|saved| saved.map(|s| s.task.ranges).unwrap_or_default())
            .map_err(|p| format!("{p:?}"))
    }
}

/// `main..HEAD` still in its field, the branch renamed with the window open, and another branch
/// under the old name: the range ends at the renamed branch, whose context it is.
#[test]
fn a_range_typed_before_a_rename_is_saved_with_the_renamed_branchs_commits() -> Result<(), String> {
    let mut f = Fixture::new("task range rename")?;
    f.repo.branch("topic", "main")?;
    f.repo.commit("t.txt", "t\n", "t")?;
    let topic = f.repo.tip("topic")?;
    f.repo.checkout("main")?;
    f.open("topic")?;
    f.at()?.new_range = "main..HEAD".to_owned();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    f.repo.git(&["branch", "-m", "topic", "renamed"])?;
    f.repo.git(&["branch", "topic", "main"])?;
    f.act(TaskAct::Save)?;

    let saved = f.ranges("renamed")?;
    assert_eq!(saved.len(), 1, "{:?}", f.window()?);
    assert_eq!((&saved[0].to, saved[0].on_branch), (&topic, true));
    assert_eq!(f.ranges("topic")?, []);
    let window = f.at()?;
    assert_eq!(
        (window.branch.as_str(), window.new_range.as_str()),
        ("renamed", "")
    );
    assert_eq!(window.draft.ranges, saved);
    assert!(window.untouched(), "nothing is left to save");

    // They go along, and with the context of a branch that is gone, on the same commits.
    f.repo.git(&["branch", "-m", "renamed", "again"])?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.ranges("again")?, saved);
    f.repo.git(&["branch", "-D", "again"])?;
    f.open("a")?;
    let left = f.at()?.leftover(&refname("again")).ok_or("not offered")?;
    let line = format!("main..HEAD ({}..{})", &saved[0].from[..8], &topic[..8]);
    assert_eq!(super::leftovers::whole(&left), line);
    f.act(TaskAct::Adopt(refname("again")))?;
    assert_eq!(f.at()?.draft.ranges, saved);
    assert_eq!(f.ranges("a")?, saved);
    Ok(())
}

/// What is in the range's field is typed text like any other.
#[test]
fn a_range_in_its_field_neither_replaces_a_change_elsewhere_nor_is_lost_to_it() -> Result<(), String>
{
    let mut f = Fixture::new("task range changed")?;
    f.open("a")?;
    f.at()?.new_range = "main..b".to_owned();
    assert!(!f.at()?.adopts(), "another's context would mix with it");
    f.elsewhere("a", "elsewhere")?;
    f.act(TaskAct::Refresh)?;
    assert_eq!(f.window()?.1, "", "the fields aren't filled in over it");
    f.act(TaskAct::Save)?;
    let (_, _, said, failed) = f.window()?;
    assert!(failed && said.contains("elsewhere"), "{said}");
    assert_eq!(f.at()?.new_range, "main..b");
    assert_eq!(f.at()?.draft.ranges, []);
    // Told what is there, the user may replace it.
    f.act(TaskAct::Save)?;
    assert_eq!(f.ranges("a")?.len(), 1);
    assert_eq!(f.step("a")?.as_deref(), Some(""));

    // A refusal shows the ranges it is about.
    f.at()?.draft.next_step = "typed".to_owned();
    let task = Task {
        ranges: f.ranges("a")?,
        issue: "https://example.com/1".to_owned(),
        ..Task::default()
    };
    let folder = store::folder(f.repo.path())?;
    store::save(&folder, &refname("a"), None, f.repo.path(), task, now())?;
    f.act(TaskAct::Save)?;
    assert!(f.window()?.2.contains("main..b ("), "{}", f.window()?.2);
    Ok(())
}

#[test]
fn removing_a_context_empties_the_ranges_field_too() -> Result<(), String> {
    let mut f = Fixture::new("task range removed")?;
    f.elsewhere("a", "saved")?;
    f.open("a")?;
    f.at()?.new_range = "main..".to_owned();
    // Not when it is refused: something else is there than was shown.
    f.elsewhere("a", "later")?;
    f.act(TaskAct::Delete)?;
    assert_eq!((f.window()?.3, &*f.at()?.new_range), (true, "main.."));
    f.act(TaskAct::Delete)?;
    assert_eq!(f.window()?.2, "Removed.");
    assert_eq!(f.at()?.new_range, "");
    assert_eq!(f.step("a")?, None);
    Ok(())
}

/// Nothing is saved without what is in the range's field: "Saved." would hide that it wasn't,
/// and a window closed meanwhile would lose it.
#[test]
fn a_range_that_cannot_be_pinned_holds_the_save_back() -> Result<(), String> {
    let mut f = Fixture::new("task range refused")?;
    f.open("a")?;
    f.type_step("typed")?;
    f.at()?.new_range = "main...b".to_owned();
    f.act(TaskAct::Save)?;
    let (_, _, said, failed) = f.window()?;
    assert!(failed && said.contains("two dots"), "{said}");
    assert_eq!(f.step("a")?, None);

    let numbered = |n| Range::typed(&format!("main~{n}..b")).ok_or("not taken");
    f.at()?.draft.ranges = (0..20).map(numbered).collect::<Result<_, _>>()?;
    f.at()?.new_range = "main..b".to_owned();
    f.act(TaskAct::Save)?;
    let (_, _, said, failed) = f.window()?;
    assert!(failed && said.contains("At most 20"), "{said}");
    assert_eq!((f.step("a")?, &*f.at()?.new_range), (None, "main..b"));

    // One already pinned needs no room, and nothing typed holds nothing back.
    f.at()?.draft.ranges.clear();
    f.at()?.new_range = "  ".to_owned();
    f.act(TaskAct::Save)?;
    assert_eq!(f.step("a")?.as_deref(), Some("typed"));
    Ok(())
}

/// The window learns by itself that the branch checked out was renamed: its commands run there.
#[test]
fn the_window_follows_a_rename_of_the_branch_checked_out() -> Result<(), String> {
    let mut f = Fixture::new("task range checked out")?;
    f.repo.branch("topic", "main")?;
    f.repo.commit("t.txt", "t\n", "t")?;
    let ctx = f.ctx.clone();
    f.tab = super::tab_tests::opened(&f.repo, &ctx)?;
    f.open("topic")?;
    f.at()?.new_range = "main..HEAD".to_owned();
    f.repo.git(&["branch", "-m", "topic", "renamed"])?;
    f.tab.refresh(&ctx);
    super::tab_tests::settle(&mut f.tab, &ctx, |tab| {
        tab.refs.current.as_deref() == Some("renamed")
    })?;
    let requests = f.tab.task_context.requests;
    f.tab.recheck_task_branch(&ctx);
    super::tab_tests::settle(&mut f.tab, &ctx, super::tab_tests::read_in)?;
    assert_eq!(f.window()?.0, "renamed");
    assert_eq!(f.at()?.new_range, "main..HEAD", "what is typed stays");
    // Once: the branch checked out is the one of that read now.
    f.tab.recheck_task_branch(&ctx);
    assert_eq!(f.tab.task_context.requests, requests + 1);
    Ok(())
}
