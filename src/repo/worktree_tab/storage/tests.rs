//! _Worktree storage_ through the tab, as the window drives it, and what the window lets be
//! clicked.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Final, StorageAct};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

const HASH: &str = "0123456789abcdef";

/// Takes in what the tab's background work sends until `done` holds and it is idle.
fn settle(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    done: impl Fn(&RepoTab) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        crate::repo::hang_diagnostics::poll(tab, ctx);
        // Counting the worktrees' changes runs git in them: on Windows they can't be moved then.
        if done(tab) && !tab.is_busy() && !tab.counting_worktrees {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the tab never settled".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Nothing is being read or done in the window.
fn rests(tab: &RepoTab) -> bool {
    (tab.worktree_storage.window.as_ref()).is_some_and(|w| {
        !w.running
            && w.listing.is_none()
            && w.hibernated.is_some()
            && w.seen.values().all(|s| s.pending.is_none())
    })
}

fn act(tab: &mut RepoTab, act: StorageAct, ctx: &egui::Context) -> Result<(), String> {
    tab.apply(Action::WorktreeStorage(act), ctx);
    settle(tab, ctx, rests)
}

fn said(tab: &RepoTab) -> Option<(String, bool)> {
    tab.worktree_storage.window.as_ref()?.said.clone()
}

fn hibernated(tab: &RepoTab) -> Result<Vec<super::hibernation::Listed>, String> {
    let window = tab.worktree_storage.window.as_ref().ok_or("closed")?;
    window.hibernated.clone().ok_or("not read")?
}

/// A repository with an unmerged branch in a worktree inside it, with a build there.
fn fixture(name: &str) -> Result<(TestRepo, PathBuf), String> {
    let text = |e: std::io::Error| e.to_string();
    let repo = TestRepo::new(name)?;
    let exclude = repo.path().join(".git/info/exclude");
    std::fs::write(exclude, "/linked/\n/target\n").map_err(text)?;
    let linked = repo.path().join("linked");
    let folder = linked.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-q", "-b", "topic", &folder])?;
    let deps = linked.join("target/debug/deps");
    std::fs::create_dir_all(&deps).map_err(text)?;
    std::fs::create_dir_all(linked.join("target/debug/.fingerprint")).map_err(text)?;
    for (file, bytes) in [
        (
            linked.join("target/CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo\n",
        ),
        (linked.join("target/debug/.cargo-lock"), ""),
        (deps.join(format!("app-{HASH}")), "binary"),
    ] {
        std::fs::write(file, bytes).map_err(text)?;
    }
    Ok((repo, linked))
}

fn opened(repo: &TestRepo, ctx: &egui::Context) -> Result<(RepoTab, PathBuf), String> {
    let mut tab = RepoTab::new(repo.path().to_path_buf(), ctx);
    settle(&mut tab, ctx, |t| !t.opening())?;
    tab.worktrees = crate::git::worktrees(repo.path(), None)?;
    let linked = (tab.worktrees.iter())
        .find(|w| !w.main)
        .map(|w| w.path.clone())
        .ok_or("no linked worktree")?;
    Ok((tab, linked))
}

#[test]
fn build_output_goes_then_the_worktree_and_it_comes_back() -> Result<(), String> {
    let (repo, _) = fixture("storage tab")?;
    let ctx = egui::Context::default();
    let (mut tab, linked) = opened(&repo, &ctx)?;
    let open = StorageAct::Open(Some(linked.clone()));
    tab.apply(Action::WorktreeStorage(open.clone()), &ctx);
    assert!(tab.worktree_storage_reads(), "the tab doesn't sleep now");
    act(&mut tab, open, &ctx)?;
    assert!(!tab.worktree_storage_reads());
    act(&mut tab, StorageAct::DeleteBuild(linked.clone()), &ctx)?;
    let (text, failed) = said(&tab).ok_or("said nothing")?;
    assert!(!failed && text.contains("6 B"), "{text}");
    assert!(
        !linked
            .join(format!("target/debug/deps/app-{HASH}"))
            .exists()
    );
    // Looked at again by itself, so it can go straight away.
    act(&mut tab, StorageAct::Hibernate(linked.clone()), &ctx)?;
    assert_eq!(said(&tab).map(|s| s.1), Some(false), "{:?}", said(&tab));
    assert!(!linked.exists());
    let listed = hibernated(&tab)?;
    let id = listed.first().ok_or("not listed")?.record.id.clone();

    // Deleting what is kept takes a second ask, of the same thing.
    act(&mut tab, StorageAct::Purge(id.clone()), &ctx)?;
    act(&mut tab, StorageAct::Forget(id.clone()), &ctx)?;
    let window = tab.worktree_storage.window.as_ref().ok_or("closed")?;
    assert_eq!(window.armed, Some((id.clone(), Final::Forget)));
    assert!(hibernated(&tab)?.iter().all(|h| h.retained.is_some()));
    act(&mut tab, StorageAct::Purge(id.clone()), &ctx)?;
    act(&mut tab, StorageAct::Purge(id.clone()), &ctx)?;
    assert!(hibernated(&tab)?.iter().all(|h| h.retained.is_none()));

    act(&mut tab, StorageAct::Restore(id), &ctx)?;
    assert_eq!(said(&tab).map(|s| s.1), Some(false), "{:?}", said(&tab));
    assert!(linked.join("base.txt").is_file());
    assert_eq!(hibernated(&tab)?, []);
    act(&mut tab, StorageAct::Open(None), &ctx)?;
    tab.apply(Action::WorktreeStorage(StorageAct::Close), &ctx);
    assert!(tab.worktree_storage.window.is_none());
    Ok(())
}

#[test]
fn a_worktree_open_in_a_view_is_not_put_away() -> Result<(), String> {
    let (repo, _) = fixture("storage in use")?;
    let ctx = egui::Context::default();
    let (mut tab, linked) = opened(&repo, &ctx)?;
    act(&mut tab, StorageAct::Open(Some(linked.clone())), &ctx)?;
    // Opened after it was looked at: asked again just before.
    let other = RepoTab::new(linked.clone(), &ctx);
    for step in [
        StorageAct::DeleteBuild(linked.clone()),
        StorageAct::Hibernate(linked.clone()),
    ] {
        act(&mut tab, step, &ctx)?;
        let (text, failed) = said(&tab).ok_or("said nothing")?;
        assert!(failed && text.contains("open in another tab"), "{text}");
        assert!(
            linked
                .join(format!("target/debug/deps/app-{HASH}"))
                .exists()
        );
    }
    drop(other);
    Ok(())
}

#[test]
fn nothing_is_read_for_a_repository_on_another_machine() -> Result<(), String> {
    let repo = TestRepo::new("storage remote")?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new(repo.path().to_path_buf(), &ctx);
    settle(&mut tab, &ctx, |t| !t.opening())?;
    let here = std::mem::replace(&mut tab.path, "ssh://nowhere.invalid/repo".into());
    let open = StorageAct::Open(Some(Path::new("ssh://nowhere.invalid/tree").into()));
    let (_, jobs) = crate::repo::messages::record_jobs(|| {
        tab.apply(Action::WorktreeStorage(open), &ctx);
    });
    assert!(jobs.is_empty());
    assert!((tab.worktree_storage.window.as_ref()).is_some_and(|w| w.unavailable));
    tab.path = here;
    Ok(())
}

#[test]
fn the_window_asks_for_agreement_before_deleting() -> Result<(), String> {
    use egui_kittest::{Harness, kittest::Queryable};
    let (repo, _) = fixture("storage window")?;
    let ctx = egui::Context::default();
    let (mut tab, linked) = opened(&repo, &ctx)?;
    act(&mut tab, StorageAct::Open(Some(linked.clone())), &ctx)?;
    let fonts = std::cell::Cell::new(false);
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 720.0))
        .build_ui_state(
            move |ui, state: &mut (RepoTab, Vec<Action>)| {
                if !fonts.replace(true) {
                    crate::theme::install_fonts(ui.ctx());
                    return;
                }
                state.0.worktree_storage_window(ui.ctx(), &mut state.1);
            },
            (tab, Vec::new()),
        );
    h.run_steps(3);
    let click = |h: &mut Harness<'_, (RepoTab, Vec<Action>)>, label: &str| {
        h.get_by_label(label).click();
        h.run_steps(2);
    };
    click(&mut h, "Delete build output");
    assert!(h.state().1.is_empty(), "not agreed to yet");
    click(&mut h, "Delete these for good and give back 6 B");
    click(&mut h, "Delete build output");
    let asked = |h: &Harness<'_, (RepoTab, Vec<Action>)>, act: &StorageAct| {
        (h.state().1.iter()).any(|a| matches!(a, Action::WorktreeStorage(s) if s == act))
    };
    assert!(asked(&h, &StorageAct::DeleteBuild(linked)));
    let (tab, acts) = h.state_mut();
    assert!(tab.escape_worktree_storage(acts));
    assert!(asked(&h, &StorageAct::Close));
    Ok(())
}
