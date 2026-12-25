//! A pull request read answers only the request it was asked for (#195): details or files
//! asked for before a newer `load_pr` (or of a page no longer shown) never replace what the
//! newer read brought, whichever order they answer in, and the newer one applies.

use super::*;
use crate::repo::messages::record_jobs;

type Job = Box<dyn FnOnce() -> Msg + Send>;

fn tab(ctx: &egui::Context) -> RepoTab {
    RepoTab::new_deferred("/nonexistent/pr-stale-replies".into(), ctx)
}

fn details(number: u64, head: char, title: &str) -> PrDetails {
    PrDetails {
        number,
        title: title.to_owned(),
        state: "OPEN".into(),
        head_oid: head.to_string().repeat(40),
        ..Default::default()
    }
}

fn files(head: char, path: &str) -> PrFiles {
    PrFiles {
        from: "a".repeat(40),
        to: head.to_string().repeat(40),
        files: vec![crate::git::ChangedFile {
            status: 'M',
            path: path.to_owned(),
            old_path: None,
            added: None,
            removed: None,
        }],
    }
}

/// Asks for the page shown again, without running the read: returns its request.
fn read_again(tab: &mut RepoTab, ctx: &egui::Context) -> u64 {
    record_jobs(|| tab.load_pr(ctx));
    tab.pr_focus.read()
}

/// Hands `msg` to the tab as its channel would; returns the reads it started, not run.
fn deliver(tab: &mut RepoTab, msg: Msg, ctx: &egui::Context) -> Vec<Job> {
    record_jobs(|| tab.handle(msg, ctx)).1
}

fn answer_details(tab: &mut RepoTab, request: u64, d: Result<PrDetails, String>) -> Vec<Job> {
    deliver(
        tab,
        Msg::PrDetails(request, Box::new(d)),
        &egui::Context::default(),
    )
}

/// Whether one of `jobs` reads the files of `request`.
fn reads_files_of(jobs: Vec<Job>, request: u64) -> bool {
    jobs.into_iter()
        .any(|job| matches!(job(), Msg::PrFiles(r, _) if r == request))
}

fn view(tab: &RepoTab) -> Result<&PrView, String> {
    tab.pr_view
        .as_ref()
        .ok_or_else(|| "no pull request is shown".to_owned())
}

fn shown_title(tab: &RepoTab) -> Option<String> {
    let details = tab.pr_view.as_ref()?.details.as_ref()?.as_ref().ok()?;
    Some(details.title.clone())
}

fn shown_files(tab: &RepoTab) -> Option<String> {
    let files = tab.pr_view.as_ref()?.files.as_ref()?.as_ref().ok()?;
    files.files.first().map(|f| f.path.clone())
}

#[test]
fn older_details_answering_after_the_newer_ones_do_not_replace_them() -> Result<(), String> {
    for older in [Ok(details(7, 'c', "older")), Err("older failed".to_owned())] {
        let ctx = egui::Context::default();
        let mut tab = tab(&ctx);
        record_jobs(|| tab.open_pr(7, &ctx));
        let old = tab.pr_focus.read();
        let new = read_again(&mut tab, &ctx);
        assert!(new > old);
        let jobs = answer_details(&mut tab, new, Ok(details(7, 'b', "newer")));
        assert!(
            reads_files_of(jobs, new),
            "the newer details read its files"
        );
        assert!(!view(&tab)?.loading);
        let jobs = answer_details(&mut tab, old, older.clone());
        assert!(jobs.is_empty(), "no files are read for an older request");
        assert_eq!(shown_title(&tab).as_deref(), Some("newer"), "{older:?}");
        assert_eq!(view(&tab)?.head(), Some("b".repeat(40).as_str()));
        assert_eq!(view(&tab)?.request, new);
    }
    Ok(())
}

#[test]
fn older_details_answering_first_wait_for_the_newer_ones() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    record_jobs(|| tab.open_pr(7, &ctx));
    let old = tab.pr_focus.read();
    let new = read_again(&mut tab, &ctx);
    let jobs = answer_details(&mut tab, old, Ok(details(7, 'c', "older")));
    assert!(jobs.is_empty());
    assert!(view(&tab)?.details.is_none(), "an older read was shown");
    assert!(
        view(&tab)?.loading,
        "an older read ended the newer one's loading"
    );
    assert_eq!(view(&tab)?.head(), None);
    let jobs = answer_details(&mut tab, new, Ok(details(7, 'b', "newer")));
    assert!(reads_files_of(jobs, new));
    assert_eq!(shown_title(&tab).as_deref(), Some("newer"));
    assert!(!view(&tab)?.loading);
    Ok(())
}

#[test]
fn details_of_a_page_no_longer_shown_are_dropped() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    record_jobs(|| tab.open_pr(7, &ctx));
    let seven = tab.pr_focus.read();
    record_jobs(|| tab.open_pr(8, &ctx));
    let eight = tab.pr_focus.read();
    let jobs = answer_details(&mut tab, seven, Ok(details(7, 'c', "seven")));
    assert!(jobs.is_empty());
    assert_eq!(view(&tab)?.number, 8);
    assert!(view(&tab)?.details.is_none(), "pull request 7 shown as 8");
    assert!(view(&tab)?.loading);
    let jobs = answer_details(&mut tab, eight, Ok(details(8, 'b', "eight")));
    assert!(reads_files_of(jobs, eight));
    assert_eq!(shown_title(&tab).as_deref(), Some("eight"));
    Ok(())
}

#[test]
fn older_files_answering_after_the_newer_ones_do_not_replace_them() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    record_jobs(|| tab.open_pr(7, &ctx));
    let old = tab.pr_focus.read();
    // The older read's details came while it was the current one: its files are on their way.
    let jobs = answer_details(&mut tab, old, Ok(details(7, 'c', "older")));
    assert!(reads_files_of(jobs, old));
    let new = read_again(&mut tab, &ctx);
    let jobs = answer_details(&mut tab, new, Ok(details(7, 'b', "newer")));
    assert!(reads_files_of(jobs, new));
    deliver(
        &mut tab,
        Msg::PrFiles(new, Ok(files('b', "newer.rs"))),
        &ctx,
    );
    assert_eq!(shown_files(&tab).as_deref(), Some("newer.rs"));
    assert_eq!(view(&tab)?.files_request, new);
    for older in [Ok(files('c', "older.rs")), Err("older failed".to_owned())] {
        deliver(&mut tab, Msg::PrFiles(old, older), &ctx);
        assert_eq!(shown_files(&tab).as_deref(), Some("newer.rs"));
        assert_eq!(view(&tab)?.files_request, new);
    }
    Ok(())
}

#[test]
fn older_files_answering_first_are_not_shown_with_the_newer_details() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    record_jobs(|| tab.open_pr(7, &ctx));
    let old = tab.pr_focus.read();
    answer_details(&mut tab, old, Ok(details(7, 'c', "older")));
    let new = read_again(&mut tab, &ctx);
    deliver(
        &mut tab,
        Msg::PrFiles(old, Ok(files('c', "older.rs"))),
        &ctx,
    );
    assert!(
        view(&tab)?.files.is_none(),
        "an older read's files were shown"
    );
    let jobs = answer_details(&mut tab, new, Ok(details(7, 'b', "newer")));
    assert!(reads_files_of(jobs, new));
    assert!(
        view(&tab)?.files.is_none(),
        "files come only with their own read"
    );
    deliver(
        &mut tab,
        Msg::PrFiles(new, Ok(files('b', "newer.rs"))),
        &ctx,
    );
    assert_eq!(shown_files(&tab).as_deref(), Some("newer.rs"));
    Ok(())
}
