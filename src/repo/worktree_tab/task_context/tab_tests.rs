//! The task context through the tab, as the window drives it: opening a branch's context,
//! saving what is typed, the switcher's next steps, a branch that moved meanwhile, and removing
//! it.

use std::time::{Duration, Instant};

use super::check::Branch;
use super::{TaskAct, refname, store};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

/// Takes in what the tab's background work sends until `done` holds and it is idle.
pub(super) fn settle(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    done: impl Fn(&RepoTab) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        crate::repo::hang_diagnostics::poll(tab, ctx);
        if done(tab) && !tab.is_busy() {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the tab never settled".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The window's read is in and nothing is under way.
pub(super) fn read_in(tab: &RepoTab) -> bool {
    (tab.task_context.window.as_ref()).is_some_and(|w| w.read.is_some() && w.pending.is_none())
}

pub(super) fn act(tab: &mut RepoTab, act: TaskAct, ctx: &egui::Context) -> Result<(), String> {
    tab.apply(Action::TaskContext(act), ctx);
    settle(tab, ctx, read_in)
}

/// A tab on `repo`, read.
pub(super) fn opened(repo: &TestRepo, ctx: &egui::Context) -> Result<RepoTab, String> {
    let mut tab = RepoTab::new(repo.path().to_path_buf(), ctx);
    settle(&mut tab, ctx, |t| !t.opening())?;
    Ok(tab)
}

#[test]
fn the_window_saves_rechecks_lists_and_removes_a_context() -> Result<(), String> {
    let repo = TestRepo::new("task tab")?;
    repo.branch("topic", "main")?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
    settle(&mut tab, &ctx, |t| !t.opening())?;
    // The branch checked out, when none is named.
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    assert_eq!(window.branch, "topic");
    assert!(matches!(&window.read, Some(Ok(read)) if read.saved == Ok(None)));
    window.draft.next_step = "inspect ReadHeader".to_owned();
    window.draft.commands = "cargo test header\n".to_owned();
    window.draft.pins = vec!["base.txt".to_owned()];
    act(&mut tab, TaskAct::Save, &ctx)?;
    let folder = store::folder(repo.path())?;
    let saved = store::load(&folder, &refname("topic"))
        .map_err(|p| format!("{p:?}"))?
        .ok_or("not saved")?;
    assert_eq!(saved.task.next_step, "inspect ReadHeader");
    assert_eq!(saved.task.commands, ["cargo test header"]);
    assert_eq!(saved.tip, Some(repo.tip("topic")?));
    let window = tab.task_context.window.as_ref().ok_or("closed")?;
    assert_eq!(window.said, Some(("Saved.".to_owned(), false)));

    // The switcher's rows learn the next step once there are worktrees to switch between.
    let linked = std::env::temp_dir().join(format!("gitcraft task tab wt {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&linked);
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "other",
        &linked.to_string_lossy(),
    ])?;
    tab.worktrees = crate::git::worktrees(repo.path(), None).unwrap_or_default();
    tab.refresh_task_index(&ctx);
    settle(&mut tab, &ctx, |t| t.task_next_step("topic").is_some())?;
    assert_eq!(tab.task_next_step("topic"), Some("inspect ReadHeader"));
    assert_eq!(tab.task_next_step("other"), None);

    // Opened again after the branch moved: flagged, and what is typed is what was saved.
    repo.commit("more.txt", "more\n", "more")?;
    tab.apply(Action::TaskContext(TaskAct::Close), &ctx);
    assert!(tab.task_context.window.is_none());
    act(&mut tab, TaskAct::Open(Some("topic".to_owned())), &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("not open")?;
    assert_eq!(window.draft.next_step, "inspect ReadHeader");
    let fresh = match &window.read {
        Some(Ok(read)) => read.fresh.clone(),
        _ => None,
    };
    assert!(
        matches!(
            fresh.map(|f| f.branch),
            Some(Branch::Moved {
                commits: Some(1),
                ..
            })
        ),
        "{:?}",
        window
            .read
            .as_ref()
            .map(|r| r.as_ref().map(|r| r.fresh.clone()))
    );

    act(&mut tab, TaskAct::Delete, &ctx)?;
    assert_eq!(
        store::load(&folder, &refname("topic")).map_err(|p| format!("{p:?}"))?,
        None
    );
    let window = tab.task_context.window.as_ref().ok_or("closed")?;
    assert_eq!(window.said, Some(("Removed.".to_owned(), false)));
    assert_eq!(window.draft.next_step, "");
    repo.git(&["worktree", "remove", "--force", &linked.to_string_lossy()])?;
    Ok(())
}

#[test]
fn a_detached_head_has_no_task_context_to_open() -> Result<(), String> {
    let repo = TestRepo::new("task detached")?;
    repo.git(&["checkout", "-q", "--detach"])?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
    settle(&mut tab, &ctx, |t| !t.opening())?;
    assert!(!tab.task_context_offered());
    assert!(tab.task_context_palette_item().is_none());
    tab.apply(Action::TaskContext(TaskAct::Open(None)), &ctx);
    assert!(tab.task_context.window.is_none());
    Ok(())
}

/// Esc closes the window, not what is under it, and never loses something typed.
#[test]
fn escape_closes_the_window_unless_something_typed_is_unsaved() -> Result<(), String> {
    let repo = TestRepo::new("task escape")?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    let mut acts = Vec::new();
    assert!(!tab.escape_task_context(&mut acts));
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.next_step = "typed".to_owned();
    assert!(tab.escape_task_context(&mut acts));
    assert!(acts.is_empty());
    let window = tab.task_context.window.as_mut().ok_or("closed")?;
    window.draft.next_step.clear();
    assert!(tab.escape_task_context(&mut acts));
    assert!(matches!(acts[..], [Action::TaskContext(TaskAct::Close)]));
    Ok(())
}

/// Of two windows, Esc is for the one in front, even when it has to stay open.
#[test]
fn escape_is_for_the_window_in_front() -> Result<(), String> {
    use crate::repo::worktree_tab::StorageAct;
    let repo = TestRepo::new("task in front")?;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut tab = opened(&repo, &ctx)?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    tab.apply(Action::WorktreeStorage(StorageAct::Open(None)), &ctx);
    let escape = |tab: &mut RepoTab, front: egui::Id| {
        let mut acts = Vec::new();
        // A window comes up in front on its first frame; the one asked for is from the second on.
        for events in [Vec::new(), Vec::new(), vec![escape_key()]] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                tab.shortcuts(ui.ctx(), &mut acts);
                tab.task_context_window(ui.ctx(), &mut acts);
                tab.worktree_storage_window(ui.ctx(), &mut acts);
            });
            output.textures_delta.clear();
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, front));
        }
        acts
    };
    let (task, storage) = (
        tab.task_context_window_id(),
        tab.worktree_storage_window_id(),
    );
    let acts = escape(&mut tab, storage);
    assert!(matches!(
        acts[..],
        [Action::WorktreeStorage(StorageAct::Close)]
    ));
    let acts = escape(&mut tab, task);
    assert!(matches!(acts[..], [Action::TaskContext(TaskAct::Close)]));
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.next_step = "typed".to_owned();
    assert!(escape(&mut tab, task).is_empty());
    Ok(())
}

fn escape_key() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn the_window_flags_a_moved_or_gone_branch_and_unreadable_files() {
    use super::Read;
    use super::check::{Freshness, Pin};
    use super::pins::pin_note;
    use super::store::{FORMAT, Problem, Saved, Task};
    use super::view::{Tone, status};
    let saved = Saved {
        version: FORMAT,
        refname: refname("topic"),
        tip: Some("a".repeat(40)),
        saved: 1_000,
        renamed: None,
        worktree: "/code/acme".to_owned(),
        task: Task::default(),
    };
    let with = |branch: Branch| {
        let read = Read {
            saved: Ok(Some(saved.clone())),
            fresh: Some(Freshness {
                branch,
                tip: None,
                pins: Vec::new(),
                ranges: Vec::new(),
            }),
            followed: Ok(Default::default()),
        };
        status(&Ok(read), 1_060)
    };
    let moved = with(Branch::Moved {
        to: "b".repeat(40),
        commits: Some(3),
    });
    assert_eq!(moved.len(), 2);
    assert!(moved[0].0.contains("aaaaaaa") && moved[0].0.contains("/code/acme"));
    assert_eq!(moved[1].1, Tone::Warning);
    assert!(moved[1].0.contains("3 new commits"), "{moved:?}");
    assert!(moved[1].0.contains("aaaaaaa → bbbbbbb"), "{moved:?}");
    let rewritten = with(Branch::Moved {
        to: "b".repeat(40),
        commits: None,
    });
    assert!(rewritten[1].0.contains("not only by new commits"));
    assert_eq!(with(Branch::Gone)[1].1, Tone::Danger);
    assert_eq!(with(Branch::Unchanged).len(), 1);
    let unreadable = |problem: Problem| {
        let read = Read {
            saved: Err(problem),
            fresh: None,
            followed: Ok(Default::default()),
        };
        status(&Ok(read), 0)
    };
    assert_eq!(unreadable(Problem::Newer(9))[0].1, Tone::Warning);
    assert!(unreadable(Problem::Newer(9))[0].0.contains("format 9"));
    assert!(
        unreadable(Problem::Damaged("cut short".into()))[0]
            .0
            .contains("cut short")
    );
    assert_eq!(status(&Err("no git".into()), 0)[0].1, Tone::Danger);
    assert_eq!(pin_note(&Pin::Missing).map(|n| n.1), Some(Tone::Danger));
    assert_eq!(
        pin_note(&Pin::Renamed("src/b.rs".into())).map(|n| n.0),
        Some("renamed to src/b.rs since this was saved".to_owned())
    );
    assert_eq!(pin_note(&Pin::Committed { file: true }), None);
}

#[test]
fn worktree_storage_reads_the_next_steps_with_no_other_worktree_left() -> Result<(), String> {
    let repo = TestRepo::new("task storage")?;
    repo.branch("topic", "main")?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
    settle(&mut tab, &ctx, |t| !t.opening())?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.next_step = "inspect ReadHeader".to_owned();
    act(&mut tab, TaskAct::Save, &ctx)?;
    tab.refresh_task_index(&ctx);
    assert!(tab.task_context.index_read.is_none(), "nothing to switch");
    let open = crate::repo::worktree_tab::StorageAct::Open(None);
    tab.apply(Action::WorktreeStorage(open), &ctx);
    tab.refresh_task_index(&ctx);
    settle(&mut tab, &ctx, |t| t.task_next_step("topic").is_some())?;
    assert_eq!(tab.task_next_step("topic"), Some("inspect ReadHeader"));
    Ok(())
}
