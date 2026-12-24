//! The ledger in a tab: a commit written down, checked, edited and taken out again.

use std::time::{Duration, Instant};

use super::*;
use crate::git::fixture::Repo;
use crate::insights::patch_ledger::{Flag, Status, Upstream};
use crate::repo::insights::tests::draw;

impl crate::repo::insights::context::namespace_tests::Fixture for State {
    fn seed(&mut self) {
        use crate::repo::insights::context::namespace_tests::seed_slot;
        seed_slot(&mut self.read);
        seed_slot(&mut self.report);
        self.saving = true;
        self.form = Some(Entry::default());
    }
    fn assert_retired(&self) {
        use crate::repo::insights::context::namespace_tests::assert_slot_retired;
        assert_slot_retired(&self.read);
        assert_slot_retired(&self.report);
        assert!(!self.saving);
        // What is being written stays.
        assert!(self.form.is_some());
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
    state(&mut tab)?.form.as_mut().ok_or("no form")?.test = "it_works".into();
    tab.apply(act(Act::Save), &ctx);
    settle(&mut tab, &ctx)?;
    let saved = entries(&mut tab)?;
    assert_eq!((saved.len(), saved[0].commit.as_str()), (1, ours.as_str()));
    assert!(saved[0].added > 0 && state(&mut tab)?.form.is_none());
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
    assert_eq!(state(&mut tab)?.form.as_ref(), Some(&saved[0]));
    tab.apply(act(Act::Record(ours, "ours".into())), &ctx);
    let form = state(&mut tab)?.form.as_mut().ok_or("no form")?;
    assert_eq!((form.id, form.test.as_str()), (saved[0].id, "it_works"));
    form.commit = "nowhere".into();
    settle(&mut tab, &ctx)?;
    tab.apply(act(Act::Save), &ctx);
    settle(&mut tab, &ctx)?;
    // Refused: what was written stays, and so does the ledger.
    assert!(state(&mut tab)?.refused.is_some() && state(&mut tab)?.form.is_some());
    assert_eq!(entries(&mut tab)?, saved);
    tab.apply(Action::Insights(InsightsAct::Back), &ctx);
    assert!(state(&mut tab)?.form.is_none());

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
    assert!(matches!(tab.dialog, Some(Dialog::Confirm { .. })));
    assert_eq!(entries(&mut tab)?, saved);
    tab.apply(act(Act::Change(Change::Remove(saved[0].id))), &ctx);
    settle(&mut tab, &ctx)?;
    assert!(entries(&mut tab)?.is_empty());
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
