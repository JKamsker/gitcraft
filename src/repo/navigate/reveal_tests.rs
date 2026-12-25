use std::sync::Arc;

use crate::git::Commit;
use crate::repo::RepoTab;

use super::super::PendingGoto;

/// A tab with commits `a`, `b` and `c` in its graph, `a` selected.
fn tab(ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred("/nonexistent/reveal".into(), ctx);
    tab.commits = ["a", "b", "c"]
        .map(|hash| {
            Arc::new(Commit {
                hash: hash.into(),
                ..Default::default()
            })
        })
        .into();
    tab.index = (tab.commits.iter().enumerate())
        .map(|(row, commit)| (commit.hash.clone(), row))
        .collect();
    tab.selected = Some(0);
    tab
}

/// A comparison's end is marked where it is in the graph; one the graph doesn't have leaves
/// the selection, but not a stash's details, which would be of something else.
#[test]
fn marking_a_commit_moves_the_selection_only_to_a_row_there_is() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.stash_view = Some(0);
    tab.mark_commit("c");
    assert_eq!((tab.selected, tab.scroll_to), (Some(2), Some(2)));
    assert_eq!(tab.stash_view, None);

    tab.stash_view = Some(0);
    tab.scroll_to = None;
    tab.mark_commit("elsewhere");
    assert_eq!((tab.selected, tab.scroll_to), (Some(2), None));
    assert_eq!(tab.stash_view, None);
}

/// The commit shown keeps its selection when rows move under it, and loses it when gone.
#[test]
fn the_selection_follows_its_commit_when_rows_change() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.follow_selected(Some("b"));
    assert_eq!(tab.selected, Some(1));
    tab.follow_selected(Some("gone"));
    assert_eq!(tab.selected, None);
    tab.selected = Some(1);
    tab.follow_selected(None);
    assert_eq!(tab.selected, None);
}

/// A step of its own supersedes a link still paging toward its commit.
#[test]
fn a_navigation_step_ends_a_link_still_on_its_way() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.pending_goto = Some(PendingGoto::History("z".into()));
    tab.start_navigation_step();
    assert!(tab.nav_jump && tab.pending_goto.is_none());
}

/// Less room for the graph scrolls to the selected row, but not over a scroll under way.
#[test]
fn a_scroll_under_way_wins_over_keeping_the_selected_row_in_view() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.keep_selected_in_view();
    assert_eq!(tab.take_row_to_scroll_to(), Some(0));
    assert_eq!(tab.take_row_to_scroll_to(), None, "asked once");
    tab.scroll_to_row(Some(2));
    tab.keep_selected_in_view();
    assert_eq!(tab.scroll_to, Some(2));
}
