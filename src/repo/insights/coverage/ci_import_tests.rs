//! Getting the report from CI over the real diff view, headless: offered only where CI may
//! have one, refused offline, and told apart when none came.

use egui_kittest::{Harness, kittest::Queryable};

use super::ci_import::said;
use crate::insights::coverage::ci_import::{Refusal, Refused};
use crate::network::{Pause, test_pause};
use crate::repo::diff::coverage::{CoverageAct, Import};
use crate::repo::diff::{DiffAct, coverage};
use crate::repo::{Action, DiffKey, DiffView, RepoTab, messages};
use crate::settings::Settings;

thread_local! {
    /// The artifacts the view asked imports from.
    static CHOSEN: std::cell::RefCell<Vec<Option<String>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `tab`'s forge is GitHub's `owner/repo`.
fn on_github(tab: &mut RepoTab, ctx: &egui::Context) {
    tab.remotes = vec![crate::git::Remote {
        name: "origin".into(),
        url: "https://github.com/owner/repo".into(),
    }];
    tab.forge_remotes = vec![(
        "origin".into(),
        crate::forge::Hosting {
            forge: crate::forge::Forge::GitHub,
            host: "github.com".into(),
            path: "owner/repo".into(),
            web: "https://github.com".into(),
        },
    )];
    messages::record_jobs(|| tab.take_forge_selection(false, ctx));
}

/// The diff of `src/lib.rs` in the fixture's last commit; `acts` run as the app runs them,
/// but the jobs of an import are left unrun.
fn harness(name: &str, github: bool) -> Result<Harness<'static, RepoTab>, String> {
    let repo = crate::git::fixture::Repo::new(name)?;
    repo.commit("one", &[("src/lib.rs", Some("fn a() {}\n"))])?;
    let hash = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    if github {
        on_github(&mut tab, &ctx);
    }
    let key = DiffKey::Commit {
        hash,
        path: "src/lib.rs".into(),
    };
    let data =
        crate::repo::diff::load(repo.path(), &key, crate::git::DiffOptions::default(), false)?;
    let mut view = DiffView::new(key);
    view.data = Some(Ok(data));
    tab.diff = Some(view);
    let mut styled = false;
    Ok(Harness::builder()
        .with_size([1100.0, 400.0])
        .build_ui_state(
            move |ui, tab: &mut RepoTab| {
                // The repository is there as long as the view is.
                let _here = repo.path();
                if !styled {
                    crate::theme::install_fonts(ui.ctx());
                    let mut settings = Settings::get(ui.ctx());
                    settings.diff_coverage = true;
                    settings.put_for_test(ui.ctx());
                    styled = true;
                    return;
                }
                let mut acts = Vec::new();
                egui::CentralPanel::default().show(ui, |ui| tab.diff_view(ui, &mut acts));
                for act in acts {
                    let load = matches!(act, Action::Diff(DiffAct::Coverage(CoverageAct::Load)));
                    if !load && !matches!(act, Action::Diff(DiffAct::Coverage(_))) {
                        continue;
                    }
                    if let Action::Diff(DiffAct::Coverage(CoverageAct::Import(name))) = &act {
                        CHOSEN.with(|c| c.borrow_mut().push(name.clone()));
                    }
                    let (_, jobs) = messages::record_jobs(|| tab.apply(act, ui.ctx()));
                    if load {
                        for job in jobs {
                            tab.handle(job(), ui.ctx());
                        }
                    }
                }
                crate::a11y::end_frame(ui.ctx());
            },
            tab,
        ))
}

fn text(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

fn view(tab: &mut RepoTab) -> Result<&mut coverage::Overlay, String> {
    let view = tab.diff.as_mut().ok_or("no diff open")?;
    Ok(&mut view.coverage)
}

/// Getting the report of the commit open stands at `import`.
fn stands(tab: &mut RepoTab, import: Option<Import>) -> Result<(), String> {
    let key = tab.diff.as_ref().map(|v| v.key.clone());
    let Some(DiffKey::Commit { hash, .. }) = key else {
        return Err("no commit open".into());
    };
    tab.coverage_import(&hash, import);
    Ok(())
}

#[test]
fn ci_is_offered_only_to_a_repository_with_builds() -> Result<(), String> {
    let mut h = harness("coverage-ci-none", false)?;
    h.run_steps(4);
    // No report and nowhere to get one: nothing is said, as ever.
    assert!(h.query_by_label(text("diff-coverage-none")).is_none());
    assert!(h.query_by_label(text("diff-coverage-import")).is_none());

    let mut h = harness("coverage-ci-offered", true)?;
    h.run_steps(4);
    assert!(h.query_by_label(text("diff-coverage-none")).is_some());
    h.get_by_label(text("diff-coverage-import")).click();
    h.run_steps(3);
    assert!(view(h.state_mut())?.importing());
    assert!(h.query_by_label(text("diff-coverage-importing")).is_some());
    assert!(h.query_by_label(text("diff-coverage-import")).is_none());
    // Another file's diff of the commit says so too, and doesn't start it again.
    if let Some(view) = h.state_mut().diff.as_mut() {
        view.coverage = Default::default();
    }
    h.run_steps(3);
    assert!(view(h.state_mut())?.importing());
    assert!(h.query_by_label(text("diff-coverage-import")).is_none());
    // It came: the report is read again (there is none here, so it is offered again).
    stands(h.state_mut(), None)?;
    h.run_steps(3);
    assert!(h.query_by_label(text("diff-coverage-import")).is_some());
    Ok(())
}

#[test]
fn an_import_ends_even_when_the_forge_was_chosen_again_meanwhile() -> Result<(), String> {
    let mut h = harness("coverage-ci-forge", true)?;
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let tab = h.state_mut();
    let ((), jobs) = messages::record_rejected_jobs(|| tab.import_diff_coverage(None, &ctx));
    assert!(view(tab)?.importing());
    tab.forge_generation += 1;
    for job in jobs {
        tab.handle(job(), &ctx);
    }
    assert!(!view(tab)?.importing());
    h.run_steps(3);
    assert!(
        h.query_by_label(text("diff-coverage-import-again"))
            .is_some()
    );
    Ok(())
}

#[test]
fn offline_mode_refuses_and_says_why() -> Result<(), String> {
    let mut h = harness("coverage-ci-offline", true)?;
    h.run_steps(4);
    let offline = test_pause::set(Some(Pause::Switch));
    h.get_by_label(text("diff-coverage-import")).click();
    h.run_steps(3);
    drop(offline);
    let why = said(Refusal::Failed(Pause::Switch.why().to_owned()).into());
    let Import::Failed { said, .. } = why else {
        return Err("not refused".into());
    };
    assert!(h.query_by_label(&said).is_some(), "{said}");
    assert!(
        h.query_by_label(text("diff-coverage-import-again"))
            .is_some()
    );
    Ok(())
}

#[test]
fn the_artifact_can_be_chosen_when_none_is_the_reports() -> Result<(), String> {
    let mut h = harness("coverage-ci-choose", true)?;
    h.run_steps(4);
    let refused = Refused {
        why: Refusal::NoArtifact,
        artifacts: vec!["binaries".to_owned(), "unit results".to_owned()],
    };
    stands(h.state_mut(), Some(said(refused)))?;
    h.run_steps(3);
    let none = text("diff-coverage-import-no-artifact");
    assert!(h.query_by_label(none).is_some());
    h.get_by_label(text("diff-coverage-import-choose")).click();
    h.run_steps(3);
    CHOSEN.with(|c| c.borrow_mut().clear());
    h.get_by_label("unit results").click();
    h.run_steps(3);
    assert!(view(h.state_mut())?.importing());
    let chosen = CHOSEN.with(|c| c.borrow().clone());
    assert_eq!(chosen, [Some("unit results".to_owned())]);
    Ok(())
}
