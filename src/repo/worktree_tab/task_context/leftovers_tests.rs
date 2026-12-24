//! Renamed branches and leftover contexts through the tab and its window.

use super::follow::Followed;
use super::store::{FORMAT, Saved, Task};
use super::tab_tests::{act, read_in, settle};
use super::{Draft, Read, TaskAct, Window, refname, store};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

#[test]
fn the_window_goes_along_with_a_rename_and_takes_over_a_deleted_branchs_context()
-> Result<(), String> {
    let repo = TestRepo::new("task tab rename")?;
    repo.git(&["branch", "gone"])?;
    repo.git(&["branch", "spare"])?;
    repo.branch("topic", "main")?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
    settle(&mut tab, &ctx, |t| !t.opening())?;
    let write = |tab: &mut RepoTab, branch: &str, step: &str| -> Result<(), String> {
        act(tab, TaskAct::Open(Some(branch.to_owned())), &ctx)?;
        let window = tab.task_context.window.as_mut().ok_or("not open")?;
        window.draft.next_step = step.to_owned();
        act(tab, TaskAct::Save, &ctx)
    };
    let steps = || -> Result<Vec<(String, String)>, String> {
        Ok(store::list(&store::folder(repo.path())?)
            .into_iter()
            .collect())
    };
    write(&mut tab, "gone", "from the deleted one")?;
    write(&mut tab, "topic", "inspect")?;

    // Renamed while the window is open: what is typed then is saved for the new name.
    repo.git(&["branch", "-m", "topic", "renamed"])?;
    repo.git(&["branch", "-D", "gone"])?;
    let window = tab.task_context.window.as_mut().ok_or("closed")?;
    window.draft.next_step = "inspect more".to_owned();
    act(&mut tab, TaskAct::Save, &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("closed")?;
    assert_eq!(window.branch, "renamed");
    assert_eq!(window.said, Some(("Saved.".to_owned(), false)));
    assert_eq!(
        steps()?,
        [
            (refname("gone"), "from the deleted one".to_owned()),
            (refname("renamed"), "inspect more".to_owned())
        ]
    );

    // It has a context, so it can't take another over; a branch without one can.
    let adopt = || TaskAct::Adopt(refname("gone"));
    tab.apply(Action::TaskContext(adopt()), &ctx);
    assert!(read_in(&tab), "nothing was started");
    act(&mut tab, TaskAct::Open(Some("spare".to_owned())), &ctx)?;
    act(&mut tab, adopt(), &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("closed")?;
    assert_eq!(
        window.said,
        Some(("Moved to this branch.".to_owned(), false))
    );
    assert_eq!(window.draft.next_step, "from the deleted one");
    assert!(
        matches!(&window.read, Some(Ok(read)) if read.followed.as_ref().is_ok_and(|f| f.leftovers.is_empty()))
    );

    // Removing a leftover leaves the window's own context alone.
    repo.git(&["branch", "-D", "spare"])?;
    act(&mut tab, TaskAct::Open(Some("renamed".to_owned())), &ctx)?;
    // Not once the branch is back, though: the context is its own again.
    repo.git(&["branch", "spare"])?;
    act(&mut tab, TaskAct::Discard(refname("spare")), &ctx)?;
    assert_eq!(steps()?.len(), 2);
    repo.git(&["branch", "-D", "spare"])?;
    act(&mut tab, TaskAct::Refresh, &ctx)?;
    act(&mut tab, TaskAct::Discard(refname("spare")), &ctx)?;
    assert_eq!(steps()?, [(refname("renamed"), "inspect more".to_owned())]);
    Ok(())
}

#[test]
fn the_window_lists_the_contexts_of_branches_that_are_gone() {
    use egui_kittest::kittest::Queryable;
    let left = Saved {
        version: FORMAT,
        refname: refname("gone"),
        tip: None,
        saved: 1_000,
        renamed: None,
        worktree: "/code/acme".to_owned(),
        task: Task {
            commands: vec!["cargo test header".to_owned()],
            ..Task::default()
        },
    };
    let window = Window {
        branch: "topic".to_owned(),
        since: 0,
        checked_out: None,
        was: None,
        draft: Draft::default(),
        base: Ok(None),
        read: Some(Ok(Read {
            saved: Ok(None),
            fresh: None,
            followed: Ok(Followed {
                name: refname("topic"),
                moved: vec![(refname("before"), refname("topic"))],
                blocked: vec![
                    (refname("topic"), refname("after")),
                    (refname("gone"), refname("topic")),
                ],
                leftovers: vec![left],
                unreadable: 2,
                ..Followed::default()
            }),
        })),
        pending: None,
        saving: false,
        said: None,
        new_pin: String::new(),
        new_range: String::new(),
        unavailable: false,
    };
    let notes = super::leftovers::notes(&window);
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(notes[0].0.contains("came along from before"), "{notes:?}");
    assert!(notes[1].0.contains("called after now"), "{notes:?}");
    assert!(notes[2].0.contains("was called gone"), "{notes:?}");
    assert!(notes[3].0.contains("2 saved contexts"), "{notes:?}");
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, (window, acts): &mut (Window, Vec<Action>)| {
            super::leftovers::show(ui, window, acts);
        },
        (window, Vec::new()),
    );
    harness
        .get_by_label("1 context of a branch that no longer exists")
        .click();
    harness.run();
    // Known by what it holds, a next step or not.
    harness.get_by_label("cargo test header");
    harness.get_by_label_contains("is called topic now");
    harness.get_by_label("Use for this branch").click();
    harness.run();
    harness.get_by_label("Remove").click();
    harness.run();
    let acts: Vec<String> = (harness.state().1.iter())
        .map(|act| match act {
            Action::TaskContext(act) => format!("{act:?}"),
            _ => "something else".to_owned(),
        })
        .collect();
    assert_eq!(
        acts,
        [
            r#"Adopt("refs/heads/gone")"#,
            r#"Discard("refs/heads/gone")"#
        ]
    );
}
