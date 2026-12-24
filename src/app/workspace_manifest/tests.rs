//! The two dialogs against real repositories: a workspace pinned, the file opened, and its
//! worktrees in a workspace.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::opening::Opening;
use super::pinning::Pinning;
use crate::across::manifest::{Found, LABELS};
use crate::across::workspaces::Workspaces;
use crate::git::stack::test_repo::TestRepo;

fn until(mut done: impl FnMut() -> bool) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        if Instant::now() > deadline {
            return Err("it never ended".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn repo(name: &str) -> Result<TestRepo, String> {
    let repo = TestRepo::new(name)?;
    let url = format!("https://example.invalid/shop/{name}.git");
    repo.git(&["remote", "add", "origin", &url])?;
    Ok(repo)
}

fn read(workspaces: &Workspaces) -> Result<Pinning, String> {
    let mut pinning = Pinning::new(workspaces.list.first().ok_or("no workspace")?);
    pinning.read(&egui::Context::default());
    until(|| {
        pinning.poll();
        !pinning.is_reading()
    })?;
    Ok(pinning)
}

fn settle(opening: &mut Opening) -> Result<(), String> {
    until(|| {
        opening.poll();
        !opening.busy()
    })
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("gitcraft-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self(dir))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_pinned_workspace_opens_in_a_workspace_of_its_own() -> Result<(), String> {
    let (backend, sdk) = (repo("manifest-backend")?, repo("manifest-sdk")?);
    let mut workspaces = Workspaces::default();
    let shop = workspaces.create("Shop ü")?;
    for repo in [&backend, &sdk] {
        workspaces.add_repo(shop, repo.path());
    }
    let mut pinning = read(&workspaces)?;
    pinning.label = Some(LABELS[1]);
    let at = Folder::new("manifest-dialog")?;
    let file = at.0.join("gitcraft-workspace.json");
    pinning.save(&file);
    assert_eq!(
        pinning.said.as_ref().map(|s| s.1),
        Some(false),
        "{:?}",
        pinning.said
    );

    let ctx = egui::Context::default();
    // Only one of them is known here; the other is chosen by hand.
    let mut opening = Opening::new(&file, vec![backend.path().to_owned()]);
    let label = opening.manifest.as_ref().map(|m| m.label.clone());
    assert_eq!(label, Ok(Some(LABELS[1].to_owned())));
    opening.resolve(&ctx);
    settle(&mut opening)?;
    assert_eq!(opening.ready(), 1);
    assert_eq!(opening.rows[1].found, Some(Found::NoRepository));
    assert!(
        Path::new(&opening.folder).is_absolute(),
        "{}",
        opening.folder
    );
    opening.choose(1, sdk.path().to_owned(), &ctx);
    settle(&mut opening)?;
    opening.resolve(&ctx);
    settle(&mut opening)?;
    assert_eq!(opening.ready(), 2, "the one chosen stays");
    // Another that has the commit too, chosen instead of the one found.
    let other = at.0.join("clone");
    let source = backend.path().to_string_lossy().into_owned();
    backend.git(&["clone", "-q", &source, &other.to_string_lossy()])?;
    opening.choose(0, other.clone(), &ctx);
    settle(&mut opening)?;
    opening.resolve(&ctx);
    settle(&mut opening)?;
    let chosen = Found::Ready { repo: other };
    assert_eq!(opening.rows[0].found.as_ref(), Some(&chosen));

    // One place is taken: the other worktree is made, and this one once it is free.
    let folder = at.0.join("opened");
    opening.folder = folder.to_string_lossy().into_owned();
    let made = opening.manifest.clone()?;
    let taken = folder.join(&made.repositories[1].name);
    std::fs::create_dir_all(&taken).map_err(|e| e.to_string())?;
    opening.create(&ctx);
    assert!(opening.creating());
    opening.keep(&mut workspaces);
    assert_eq!(workspaces.list.len(), 1, "not before they are made");
    settle(&mut opening)?;
    opening.keep(&mut workspaces);
    let kept: Vec<usize> = workspaces.list.iter().map(|w| w.repos.len()).collect();
    assert_eq!(kept, [2, 1]);
    assert!(matches!(opening.rows[1].made, Some(Err(_))));
    std::fs::remove_dir(&taken).map_err(|e| e.to_string())?;
    // Its workspace is renamed meanwhile, and another has its name now.
    workspaces.rename(1, "Mine")?;
    workspaces.create("Shop ü 2")?;
    opening.create(&ctx);
    settle(&mut opening)?;
    opening.keep(&mut workspaces);
    opening.keep(&mut workspaces);
    let kept: Vec<usize> = workspaces.list.iter().map(|w| w.repos.len()).collect();
    assert_eq!(kept, [2, 2, 0]);
    let kept = workspaces.list.get(1).ok_or("not kept")?;
    assert_eq!(kept.name, "Mine");
    assert_eq!(opening.workspace.as_ref(), Some(&kept.name));
    for (repo, wanted) in kept.repos.iter().zip(&made.repositories) {
        let head = crate::git::run(Some(repo), &["rev-parse", "HEAD"])?;
        assert_eq!(head.trim(), wanted.commit);
    }
    // Deleted by the user, it stays deleted.
    workspaces.remove(1);
    opening.keep(&mut workspaces);
    assert_eq!(workspaces.list.len(), 2);
    Ok(())
}

#[test]
fn a_workspace_is_pinned_whole_or_not() -> Result<(), String> {
    let backend = repo("manifest-whole")?;
    let mut workspaces = Workspaces::default();
    let shop = workspaces.create("Shop")?;
    workspaces.add_repo(shop, backend.path());
    workspaces.add_repo(shop, &backend.path().join("gone"));
    let mut pinning = read(&workspaces)?;
    assert!(pinning.manifest().is_none());
    let at = Folder::new("manifest-whole")?;
    let file = at.0.join("gitcraft-workspace.json");
    pinning.save(&file);
    assert!(!file.exists());
    Ok(())
}

#[test]
fn the_dialogs_say_what_is_missing_in_german_too() -> Result<(), String> {
    use egui_kittest::{Harness, kittest::Queryable};
    let backend = repo("manifest-german")?;
    let mut workspaces = Workspaces::default();
    let shop = workspaces.create("Shop")?;
    workspaces.add_repo(shop, backend.path());
    let mut pinning = read(&workspaces)?;
    let at = Folder::new("manifest-german")?;
    let file = at.0.join("gitcraft-workspace.json");
    pinning.save(&file);
    let mut opening = Opening::new(&file, Vec::new());
    opening.resolve(&egui::Context::default());
    settle(&mut opening)?;
    crate::i18n::set_language("de");
    let fonts = std::cell::Cell::new(false);
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 900.0))
        .build_ui_state(
            move |ui, state: &mut (Pinning, Opening)| {
                if !fonts.replace(true) {
                    crate::theme::install_fonts(ui.ctx());
                    return;
                }
                let t = crate::theme::Tokens::get(ui.ctx());
                super::view::pin(ui, &mut state.0, &t);
                ui.push_id("open", |ui| super::view::open(ui, &mut state.1, &t));
            },
            (pinning, opening),
        );
    h.run_steps(3);
    h.get_by_label("„Shop“ festhalten");
    h.get_by_label_contains("Von keinem Remote ist bekannt");
    h.get_by_label("Kundenfall").click();
    h.run_steps(2);
    assert_eq!(h.state().0.label, Some(LABELS[1]));
    h.get_by_label("„Shop“ öffnen");
    h.get_by_label_contains("Klone es zuerst");
    h.get_by_label("origin: https://example.invalid/shop/manifest-german.git");
    crate::i18n::set_language("en-US");
    Ok(())
}
