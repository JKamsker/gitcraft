//! What the conflict editor waits for in the background always answers, and only the editor that
//! asked takes it (#195).

use super::ConflictEditor;
use crate::repo::RepoTab;
use crate::repo::messages::{Msg, lose_jobs, record_jobs};

const TEXT: &str = "a\n<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> b\nc\n";

/// A tab on `path` with the conflict editor of `f` open, as opening it for the `generation`th
/// time leaves it.
fn opened(path: &str, generation: u64, ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred(path.into(), ctx);
    open(&mut tab, generation);
    tab
}

fn open(tab: &mut RepoTab, generation: u64) {
    let mut editor = ConflictEditor::from_text("f", TEXT.into(), None);
    editor.generation = generation;
    tab.conflict = Some(editor);
}

fn editor(tab: &RepoTab) -> Result<&ConflictEditor, &'static str> {
    tab.conflict.as_ref().ok_or("the conflict editor closed")
}

#[test]
fn a_solver_or_a_save_lost_before_it_ran_gives_the_editor_back() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = opened("/nonexistent/conflict-answers", 1, &ctx);
    let lost = lose_jobs(&mut tab, &ctx, |tab, ctx| {
        tab.solve_with_mergiraf(ctx);
        assert!(tab.conflict.as_ref().is_some_and(|ed| ed.solving));
    });
    assert_eq!(lost, 1);
    assert!(!editor(&tab)?.solving, "the solver keeps the editor busy");
    assert!(tab.status.as_ref().is_some_and(|s| s.raw().1));

    // On another machine, the file is written in the background.
    let mut tab = opened("ssh://nowhere.invalid/r", 1, &ctx);
    if let Some(ed) = &mut tab.conflict {
        ed.choose(0, super::Choice::Ours);
    }
    let lost = lose_jobs(&mut tab, &ctx, |tab, ctx| {
        tab.save_conflict(ctx);
        assert!(tab.conflict.as_ref().is_some_and(|ed| ed.saving));
    });
    assert_eq!(lost, 1);
    assert!(!editor(&tab)?.saving, "the editor stays read-only for good");
    assert!(tab.busy_op.is_none(), "nothing is marked resolved");
    Ok(())
}

/// The file closed and opened again while a solver works on it: its answer, for the choices of
/// the editor before, leaves the new one's alone.
#[test]
fn an_answer_for_an_editor_closed_since_is_not_taken_by_the_next_one() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = opened("/nonexistent/conflict-answers", 1, &ctx);
    let ((), jobs) = record_jobs(|| tab.solve_with_mergiraf(&ctx));
    assert_eq!(jobs.len(), 1);
    open(&mut tab, 2);
    let ((), again) = record_jobs(|| tab.solve_with_mergiraf(&ctx));
    assert_eq!(again.len(), 1);
    tab.handle(Msg::Mergiraf(1, "f".into(), Ok("solved\n".into())), &ctx);
    assert!(editor(&tab)?.solving, "the new editor's own solver runs on");
    assert_eq!(editor(&tab)?.result, TEXT);
    assert!(tab.status.is_none());
    tab.handle(Msg::Mergiraf(2, "f".into(), Ok("solved\n".into())), &ctx);
    assert!(!editor(&tab)?.solving);
    assert_eq!(editor(&tab)?.result, "solved\n");

    // A save that answers late still marks its file resolved, and gives back only its editor.
    open(&mut tab, 3);
    if let Some(ed) = &mut tab.conflict {
        ed.saving = true;
    }
    let ((), marks) = record_jobs(|| tab.handle(Msg::ConflictSaved(2, "f".into(), Ok(())), &ctx));
    assert!(!marks.is_empty() && tab.busy_op.is_some());
    assert!(editor(&tab)?.saving);
    let ((), _) =
        record_jobs(|| tab.handle(Msg::ConflictSaved(3, "f".into(), Err("x".into())), &ctx));
    assert!(!editor(&tab)?.saving);
    Ok(())
}

/// What was chosen while nothing could be solved stays; a solver that did solve one takes over.
#[test]
fn a_solver_that_solves_nothing_leaves_the_choices_made() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = opened("/nonexistent/conflict-answers", 1, &ctx);
    if let Some(ed) = &mut tab.conflict {
        ed.choose(0, super::Choice::Ours);
        ed.solving = true;
    }
    let chosen = editor(&tab)?.result.clone();
    assert_ne!(chosen, TEXT);
    tab.handle(Msg::Mergiraf(1, "f".into(), Ok(TEXT.into())), &ctx);
    assert_eq!(editor(&tab)?.result, chosen);
    assert!(!editor(&tab)?.solving && editor(&tab)?.solved().is_ok());
    tab.handle(Msg::Mergiraf(1, "f".into(), Ok("solved\n".into())), &ctx);
    assert_eq!(editor(&tab)?.result, "solved\n");
    Ok(())
}
