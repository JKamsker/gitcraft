//! The ledger in a tab: a commit written down, checked, edited and taken out again.

use std::time::{Duration, Instant};

use super::*;
use crate::git::fixture::Repo;
use crate::insights::patch_ledger::{Flag, Status, Upstream};
use crate::repo::insights::tests::{awake, draw};

impl crate::repo::insights::context::namespace_tests::Fixture for State {
    fn seed(&mut self) {
        use crate::repo::insights::context::namespace_tests::seed_slot;
        seed_slot(&mut self.read);
        seed_slot(&mut self.report);
        self.saving = true;
    }
    fn assert_retired(&self) {
        use crate::repo::insights::context::namespace_tests::assert_slot_retired;
        assert_slot_retired(&self.read);
        assert_slot_retired(&self.report);
        assert!(!self.saving);
    }
}

fn state(tab: &mut RepoTab) -> Result<&mut State, String> {
    tab.patch_ledger_state().ok_or_else(|| "no page".to_owned())
}

/// Takes in background work until nothing is read or saved any more, drawing the page each
/// time.
fn settle(tab: &mut RepoTab, ctx: &egui::Context) -> Result<(), String> {
    let start = Instant::now();
    loop {
        tab.poll(ctx);
        draw(tab, ctx, 1200.0);
        let state = state(tab)?;
        if !state.saving && !state.read.loading && !state.report.loading {
            return Ok(());
        }
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn form(tab: &mut RepoTab) -> Result<&mut Form, String> {
    tab.insight_drafts
        .patch
        .as_mut()
        .ok_or_else(|| "no form".to_owned())
}

fn entries(tab: &mut RepoTab) -> Result<Vec<Entry>, String> {
    let loaded = state(tab)?.read.ready().ok_or("not read")?;
    Ok(loaded.ledger.entries.clone())
}

#[test]
fn a_commit_is_written_down_checked_edited_and_removed_only_when_confirmed() -> Result<(), String> {
    let repo = Repo::new("ledger-tab")?;
    repo.commit("base", &[("a.txt", Some("a\n"))])?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", "HEAD"])?;
    let ours = repo.commit("ours", &[("a.txt", Some("b\n"))])?;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    tab.apply(act(Act::Record(ours.clone(), "ours".into())), &ctx);
    settle(&mut tab, &ctx)?;
    // Opening the form writes nothing.
    assert!(entries(&mut tab)?.is_empty());
    assert!(!tab.patch_being_written());
    form(&mut tab)?.entry.test = "it_works".into();
    tab.apply(act(Act::Save), &ctx);
    settle(&mut tab, &ctx)?;
    let saved = entries(&mut tab)?;
    assert_eq!((saved.len(), saved[0].commit.as_str()), (1, ours.as_str()));
    assert!(saved[0].added > 0 && tab.insight_drafts.patch.is_none());
    let report = state(&mut tab)?.report.ready().ok_or("no report")?;
    assert!(matches!(
        report.upstream,
        Upstream::At { guessed: true, .. }
    ));
    assert!(report.entries[0].flags(Status::Carried).is_empty());

    // Recorded again, its own entry opens: also when the ledger wasn't read yet.
    tab.apply(Action::Insights(InsightsAct::Close), &ctx);
    tab.apply(act(Act::Record(ours.clone(), "ours".into())), &ctx);
    settle(&mut tab, &ctx)?;
    assert_eq!(form(&mut tab)?.entry, saved[0]);
    tab.apply(act(Act::Record(ours, "ours".into())), &ctx);
    let written = form(&mut tab)?;
    assert_eq!(written.entry, saved[0]);
    written.entry.commit = "nowhere".into();
    settle(&mut tab, &ctx)?;
    tab.apply(act(Act::Save), &ctx);
    settle(&mut tab, &ctx)?;
    // Refused: what was written stays, and so does the ledger.
    assert!(state(&mut tab)?.refused.is_some() && tab.patch_being_written());
    assert_eq!(entries(&mut tab)?, saved);
    tab.apply(act(Act::Cancel), &ctx);
    assert!(state(&mut tab)?.refused.is_none() && tab.insight_drafts.patch.is_none());

    // Upstream gets it: it is flagged, and stays as it was written.
    repo.git(&["update-ref", "refs/remotes/upstream/main", "main"])?;
    tab.apply(Action::Insights(InsightsAct::Reload), &ctx);
    settle(&mut tab, &ctx)?;
    let report = state(&mut tab)?.report.ready().ok_or("no report")?;
    let flags = report.entries[0].flags(Status::Carried);
    assert_eq!(flags, [Flag::PossiblyUpstreamed]);
    assert_eq!(entries(&mut tab)?, saved);
    tab.apply(Action::Insights(InsightsAct::ToggleTable), &ctx);
    draw(&mut tab, &ctx, 600.0);

    // Taking it out is asked first.
    tab.apply(act(Act::AskRemove(saved[0].id)), &ctx);
    assert!(matches!(*tab.dialog, Some(Dialog::Confirm { .. })));
    assert_eq!(entries(&mut tab)?, saved);
    tab.apply(act(Act::Change(Change::Remove(saved[0].id))), &ctx);
    settle(&mut tab, &ctx)?;
    assert!(entries(&mut tab)?.is_empty());
    Ok(())
}

#[test]
fn what_is_written_and_not_saved_is_only_lost_when_cancelled() -> Result<(), String> {
    let repo = Repo::new("ledger-tab-unsaved")?;
    let one = repo.commit("one", &[("a.txt", Some("a\n"))])?;
    let two = repo.commit("two", &[("a.txt", Some("b\n"))])?;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    tab.apply(act(Act::Record(one.clone(), "one".into())), &ctx);
    settle(&mut tab, &ctx)?;
    form(&mut tab)?.entry.purpose = "why".into();
    let written = form(&mut tab)?.clone();
    // Not by Esc, another commit, reading again, or a page opened over it.
    let ways = [
        Action::Insights(InsightsAct::Back),
        act(Act::Record(two.clone(), "two".into())),
        Action::Insights(InsightsAct::Reload),
        Action::Insights(InsightsAct::Close),
        Action::Insights(InsightsAct::Open(Kind::PatchLedger)),
    ];
    for way in ways {
        let refuses = matches!(
            way,
            Action::Insights(InsightsAct::Back | InsightsAct::PatchLedger(_))
        );
        tab.apply(way, &ctx);
        if refuses {
            let unsaved = Some(text("patch-ledger-unsaved"));
            assert_eq!(state(&mut tab)?.refused.as_deref(), unsaved);
        }
        if tab.insights.is_some() {
            settle(&mut tab, &ctx)?;
        }
        assert_eq!(*form(&mut tab)?, written);
        assert_eq!(tab.unfinished_anywhere(), Some(text("repo-core-4242")));
    }
    // Saved while the page was closed, it isn't asked for again.
    tab.apply(act(Act::Save), &ctx);
    tab.apply(Action::Insights(InsightsAct::Close), &ctx);
    let start = Instant::now();
    while crate::insights::patch_ledger::load(repo.path())?
        .ledger
        .entries
        .is_empty()
    {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
    tab.apply(Action::Insights(InsightsAct::Open(Kind::PatchLedger)), &ctx);
    settle(&mut tab, &ctx)?;
    assert!(tab.insight_drafts.patch.is_none());

    // Changed elsewhere while its form was open: refused, and both are kept.
    let id = entries(&mut tab)?[0].id;
    tab.apply(act(Act::Edit(id)), &ctx);
    form(&mut tab)?.entry.link = "mine".into();
    let loaded = ledger::load(repo.path())?;
    let was = loaded.ledger.entries[0].clone();
    let entry = Entry {
        test: "theirs".into(),
        ..was.clone()
    };
    let theirs = ledger::change(
        repo.path(),
        &loaded,
        Change::Put {
            entry: Box::new(entry),
            was: Box::new(was),
        },
    )?;
    for _ in 0..2 {
        tab.apply(act(Act::Save), &ctx);
        settle(&mut tab, &ctx)?;
        assert!(state(&mut tab)?.refused.is_some());
        assert_eq!(form(&mut tab)?.entry.link, "mine");
        tab.apply(Action::Insights(InsightsAct::Reload), &ctx);
        settle(&mut tab, &ctx)?;
    }
    assert_eq!(entries(&mut tab)?, theirs.ledger.entries);
    Ok(())
}

#[test]
fn a_damaged_ledger_is_said_and_never_written_over() -> Result<(), String> {
    let repo = Repo::new("ledger-tab-damaged")?;
    let commit = repo.commit("base", &[("a.txt", Some("a\n"))])?;
    let folder = repo.path().join(".git/gitcraft");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join("patch-ledger.json");
    std::fs::write(&file, "{").map_err(|e| e.to_string())?;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    tab.apply(act(Act::Record(commit, "base".into())), &ctx);
    settle(&mut tab, &ctx)?;
    assert!(state(&mut tab)?.read.error().is_some());
    tab.apply(act(Act::Save), &ctx);
    settle(&mut tab, &ctx)?;
    let now = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    assert_eq!(now, "{");
    Ok(())
}

/// One pass of the page with `events`, the shortcuts before it as in the window.
fn pass(tab: &mut RepoTab, ctx: &egui::Context, events: Vec<egui::Event>) {
    let mut acts = Vec::new();
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        tab.shortcuts(ui.ctx(), &mut acts);
        egui::CentralPanel::default().show(ui, |ui| tab.insights_ui(ui, &mut acts));
    })
    .drop_without_applying_deltas();
    for act in acts {
        tab.apply(act, ctx);
    }
}

#[test]
fn the_form_opens_with_the_keyboard_and_keeps_it() -> Result<(), String> {
    let repo = Repo::new("ledger-tab-keys")?;
    let commit = repo.commit("base", &[("a.txt", Some("a\n"))])?;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    awake(&mut tab, &ctx);
    tab.apply(act(Act::Record(commit, "base".into())), &ctx);
    let start = Instant::now();
    while state(&mut tab)?.read.ready().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(10));
        tab.poll(&ctx);
    }
    pass(&mut tab, &ctx, Vec::new());
    let focused = |ctx: &egui::Context| ctx.memory(|m| m.focused());
    let field = focused(&ctx).ok_or("no field has the keyboard")?;
    // The first check puts its findings above the form.
    assert!(state(&mut tab)?.report.ready().is_none());
    settle(&mut tab, &ctx)?;
    assert!(state(&mut tab)?.report.ready().is_some());
    pass(&mut tab, &ctx, vec![egui::Event::Text("!".into())]);
    assert_eq!(focused(&ctx), Some(field));
    assert!(form(&mut tab)?.entry.purpose.contains('!'));
    // So does reading the repository again.
    tab.refresh_on_focus(&ctx);
    pass(&mut tab, &ctx, Vec::new());
    assert_eq!(focused(&ctx), Some(field));
    // Esc only leaves the field; asked again, what isn't saved is kept.
    let esc = || {
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    settle(&mut tab, &ctx)?;
    pass(&mut tab, &ctx, Vec::new());
    pass(&mut tab, &ctx, esc());
    assert!(focused(&ctx).is_none() && state(&mut tab)?.refused.is_none());
    pass(&mut tab, &ctx, esc());
    assert!(state(&mut tab)?.refused.is_some() && tab.patch_being_written());
    Ok(())
}
