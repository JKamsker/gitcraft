use super::*;
use crate::forge::Forge;

fn numbered(number: u64) -> PullRequest {
    PullRequest {
        number,
        title: format!("Change {number}"),
        branch: format!("change-{number}"),
        base: "main".into(),
        base_oid: String::new(),
        head_repo: None,
        from_fork: false,
        sha: format!("{number:040x}"),
        author: "ann".into(),
        url: String::new(),
        draft: false,
    }
}

#[test]
fn a_newer_list_waits_while_the_shown_one_is_in_use() {
    let shown = [numbered(1), numbered(2)];
    let fresh = [numbered(3), numbered(1), numbered(2)];
    assert!(!apply_now(&shown, &fresh, Some(0.5)));
    assert!(apply_now(&shown, &fresh, Some(IN_USE_GRACE)));
    assert!(apply_now(&shown, &fresh, None));
    // Nothing would move: the same list, or none shown yet.
    assert!(apply_now(&shown, &shown, Some(0.0)));
    assert!(apply_now(&[], &fresh, Some(0.0)));
}

#[test]
fn a_list_read_while_in_use_is_kept_aside_until_asked_for() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/pr-list-pending".into(), &ctx);
    tab.prs.show(vec![numbered(1)]);
    tab.prs.from_cache = true;
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(in_use_id(&tab.path), now));
    tab.prs_arrived(vec![numbered(2), numbered(1)], &ctx);
    assert_eq!(tab.prs.shown, vec![numbered(1)]);
    assert_eq!(tab.prs.waiting, Some(vec![numbered(2), numbered(1)]));
    assert!(tab.prs.from_cache); // A pending response does not refresh displayed rows.
    tab.apply_pending_prs(&ctx);
    assert_eq!(tab.prs.shown, vec![numbered(2), numbered(1)]);
    assert!(tab.prs.waiting.is_none());
    assert!(!tab.prs.from_cache);
}

#[test]
fn seeded_pr_list_keeps_its_provenance_until_a_fresh_response_is_displayed() {
    let ctx = egui::Context::default();
    let hosting = Hosting {
        forge: Forge::GitHub,
        host: "github.com".into(),
        path: "o/r".into(),
        web: "https://github.com".into(),
    };
    let mut tab = RepoTab::new_deferred("/nonexistent/pr-list-seeded".into(), &ctx);
    let id = cache_id(tab.repo_key(), &hosting);
    ctx.data_mut(|d| d.insert_persisted(id, vec![numbered(7)]));
    tab.seed_prs(&hosting, &ctx);
    assert_eq!(tab.prs.shown, vec![numbered(7)]);
    assert!(tab.prs.from_cache);
    // Even an identical fresh response makes the displayed endpoints trustworthy.
    tab.prs_arrived(vec![numbered(7)], &ctx);
    assert!(!tab.prs.from_cache);
}

#[test]
fn a_read_after_a_failed_one_clears_its_error() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/pr-list-error".into(), &ctx);
    tab.prs.show(vec![numbered(1)]);
    tab.prs.failed("timeout".into());
    tab.prs_arrived(vec![numbered(1)], &ctx);
    assert!(tab.prs.error().is_none());
    assert_eq!(tab.prs.shown, vec![numbered(1)]);
}

#[test]
fn another_account_or_forge_drops_what_the_last_one_answered() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/pr-list-owner".into(), &ctx);
    let filled = |tab: &mut RepoTab| {
        tab.prs.show(vec![numbered(1)]);
        tab.prs.waiting = Some(vec![numbered(2)]);
        tab.prs.failed("timeout".into());
        tab.prs.ask()
    };
    let asked = filled(&mut tab);
    tab.prs.forge_changed(false);
    assert_eq!(tab.prs.shown, vec![numbered(1)], "the same repository's");
    assert!(!tab.prs.newer_waits() && tab.prs.error().is_none());
    assert_eq!(tab.prs.last_asked(), None);
    let again = filled(&mut tab);
    assert!(again >= asked);
    tab.prs.forge_changed(true);
    assert!(tab.prs.is_empty());
    filled(&mut tab);
    tab.prs.account_changed();
    assert!(tab.prs.is_empty() && !tab.prs.newer_waits() && tab.prs.error().is_none());
    // Counts as asked, so a reload does not ask before the new account's own read does.
    assert!(tab.prs.last_asked().is_some());
}

/// Another worktree of the repository opens on the list its first view shows, and nothing
/// else of it: what waited there, went wrong there or was asked there stays there.
#[test]
fn another_view_borrows_the_list_shown_and_asks_for_its_own() {
    let ctx = egui::Context::default();
    let mut first = RepoTab::new_deferred("/nonexistent/pr-list-first".into(), &ctx);
    first.prs.show(vec![numbered(1)]);
    first.prs.waiting = Some(vec![numbered(2)]);
    first.prs.failed("timeout".into());
    first.prs.ask();
    let mut second = RepoTab::new_deferred("/nonexistent/pr-list-second".into(), &ctx);
    second.borrow_pr_list(&first);
    assert_eq!(second.prs.shown, vec![numbered(1)]);
    assert!(!second.prs.is_fresh(), "superseded there already");
    assert!(!second.prs.newer_waits() && second.prs.error().is_none());
    assert_eq!(second.prs.last_asked(), None, "it asks for its own");
}

/// Signing in with another account drops the list of the one before, and a view opened under
/// it doesn't take that list from a view that still has it.
#[test]
fn another_accounts_list_is_shown_nowhere() {
    let account = |name: &str| crate::connections::Context {
        error: Some(name.into()),
        ..Default::default()
    };
    let (ann, bob) = (account("ann"), account("bob"));
    let ctx = egui::Context::default();
    let opened = |name: &str| RepoTab::new_deferred(format!("/nonexistent/{name}").into(), &ctx);
    let mut first = ann.run(|| opened("pr-list-ann"));
    first.prs.show(vec![numbered(1)]);

    let mut same = ann.run(|| opened("pr-list-ann-worktree"));
    ann.run(|| same.continue_from(&first));
    assert_eq!(same.prs.shown, vec![numbered(1)]);
    let mut other = bob.run(|| opened("pr-list-bob-worktree"));
    bob.run(|| other.continue_from(&first));
    assert!(other.prs.is_empty());

    bob.run(|| first.notice_connections(&ctx));
    assert!(first.prs.is_empty());
    assert!(first.prs.last_asked().is_some(), "older answers are late");
}
