//! Which pages an entry point that takes the big area closes, and which it leaves open (#194).
//! Every page (and each state laid over one) is open first, opened the way the app opens it;
//! each row then names what its entry point closes. Pages are not otherwise reopened.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::forge::PullRequest;
use crate::git;
use crate::repo::bakeoff::BakeAct;
use crate::repo::doctor::Section;
use crate::repo::file_comparison::{ComparisonAct, Page as LensPage};
use crate::repo::file_view::{FileTab, FileViewAct};
use crate::repo::guide::GuideAct;
use crate::repo::history_activity::Page as ActivityPage;
use crate::repo::insights::{InsightsAct, Kind};
use crate::repo::reflog::{ReflogAct, ReflogView, Source};
use crate::repo::review_workflow::{ReviewAct, ReviewSource, StoryAct};
use crate::repo::{Action, Compare, DiffKey, DiffView, RepoTab, WIP_HASH};

type Entry = fn(&mut RepoTab, &egui::Context);

/// An entry point, run over every page open (and a conflict editor too, with `conflict`).
struct Row {
    name: &'static str,
    conflict: bool,
    entry: Entry,
    /// Page names, separated by spaces.
    closes: &'static [&'static str],
}

/// What is open, by the names the table uses.
fn open_pages(tab: &RepoTab) -> BTreeSet<&'static str> {
    [
        ("diff", tab.diff.is_some()),
        ("conflict", tab.conflict.is_some()),
        ("file_view", tab.file_view.is_some()),
        ("ci", tab.ci_view.is_some()),
        ("pr", tab.pr_view.is_some()),
        ("tour", tab.tour.is_some()),
        ("insights", tab.insights.is_some()),
        ("versions", tab.versions.view.is_some()),
        ("doctor", tab.doctor.is_some()),
        ("bakeoff", tab.bakeoff.view.is_some()),
        ("timeline", tab.timeline_view.is_some()),
        ("file_comparison", tab.file_comparison.is_some()),
        ("compare", tab.compare.is_some()),
        ("activity", tab.history_activity.is_some()),
        ("reflog", tab.reflog.is_some()),
        ("symbols", tab.symbols.open),
        ("dossier", tab.dossier.open),
        ("review_document", tab.review_document.open),
    ]
    .into_iter()
    .filter_map(|(name, open)| open.then_some(name))
    .collect()
}

/// A tab with every page open at once: each is opened through its own entry point and set
/// aside, so that the next one opened doesn't close it, then all are put back.
fn every_page_open(ctx: &egui::Context, conflict: bool) -> Result<RepoTab, String> {
    let mut tab = RepoTab::new_deferred("/nonexistent/central-area".into(), ctx);
    tab.apply(Action::OpenTour, ctx);
    let tour = tab.tour.take();
    tab.apply(
        Action::OpenCi {
            sha: "c1".into(),
            run: None,
        },
        ctx,
    );
    let ci = tab.ci_view.take();
    tab.apply(Action::OpenPr(7), ctx);
    let pr = tab.pr_view.take();
    tab.apply(Action::Insights(InsightsAct::Open(Kind::Churn)), ctx);
    let insights = tab.insights.take();
    let series = |tip: &str| git::Series::new("base", tip);
    let labels = ("old".to_owned(), "new".to_owned());
    tab.open_versions("v".into(), labels, series("a"), series("b"), ctx);
    let versions = tab.versions.view.take();
    tab.apply(Action::OpenDoctor(Section::Health), ctx);
    let doctor = tab.doctor.take();
    tab.apply(Action::Bake(BakeAct::Compare(Vec::new())), ctx);
    let bakeoff = tab.bakeoff.view.take();
    tab.apply(Action::ToggleTimeline, ctx);
    let timeline = tab.timeline_view.take();
    tab.apply(Action::Comparison(ComparisonAct::Open(LensPage::Lens)), ctx);
    let file_comparison = tab.file_comparison.take();
    tab.open_activity(ActivityPage::Calendar, ctx);
    let activity = tab.history_activity.take();
    tab.apply(
        Action::Reflog(ReflogAct::Show(Source::Ref("HEAD".into()))),
        ctx,
    );
    let reflog = tab.reflog.take();

    tab.tour = tour;
    tab.ci_view = ci;
    tab.pr_view = pr;
    tab.insights = insights;
    tab.versions.view = versions;
    tab.doctor = doctor;
    tab.bakeoff.view = bakeoff;
    tab.timeline_view = timeline;
    tab.file_comparison = file_comparison;
    tab.history_activity = activity;
    tab.reflog = reflog;
    tab.diff = Some(DiffView::new(commit_diff("a.txt")));
    tab.file_view = Some(crate::repo::file_view::FileView::new(
        "a.txt",
        None,
        FileTab::File,
    ));
    tab.compare = Some(comparison());
    tab.symbols.open = true;
    tab.dossier.open = true;
    tab.review_document.open = true;
    if conflict {
        tab.conflict = Some(conflict_editor()?);
    }
    Ok(tab)
}

fn commit_diff(path: &str) -> DiffKey {
    DiffKey::Commit {
        hash: "c".repeat(40),
        path: path.into(),
    }
}

fn comparison() -> Compare {
    Compare {
        base: "main".into(),
        base_label: "main".into(),
        target: Some("topic".into()),
        target_label: "topic".into(),
        captions: [None, None],
        since_fork: true,
        data: None,
        request: 0,
    }
}

/// An editor on a file with one conflict, in a directory of its own.
fn conflict_editor() -> Result<crate::repo::conflict::ConflictEditor, String> {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("gitcraft-central-{}-{n}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = "a\n<<<<<<< ours\nb\n=======\nc\n>>>>>>> theirs\nd\n";
    std::fs::write(dir.join("f.txt"), text).map_err(|e| e.to_string())?;
    let editor = crate::repo::conflict::ConflictEditor::open(&dir, "f.txt", None);
    let _ = std::fs::remove_dir_all(&dir);
    editor.ok_or_else(|| "no conflict editor".into())
}

/// A commit in the graph (row 0), and the working tree's changes after it (row 1).
fn with_rows(tab: &mut RepoTab) {
    for hash in ["d".repeat(40), WIP_HASH.to_owned()] {
        tab.commits.push(Arc::new(git::Commit {
            hash,
            ..git::Commit::default()
        }));
    }
}

fn with_pr(tab: &mut RepoTab) {
    tab.prs.show(vec![PullRequest {
        number: 9,
        title: String::new(),
        branch: "feature".into(),
        base: "main".into(),
        base_oid: String::new(),
        sha: "e".repeat(40),
        head_repo: None,
        from_fork: false,
        author: String::new(),
        url: String::new(),
        draft: false,
    }]);
}

/// The first remote on a forge arrives, which rebinds the tab from no forge to that one.
fn with_other_forge(tab: &mut RepoTab, ctx: &egui::Context) {
    tab.remotes.push(git::Remote {
        name: "origin".into(),
        url: "https://github.com/o/r".into(),
    });
    let hosting = crate::forge::Hosting {
        forge: crate::forge::Forge::GitHub,
        host: "github.com".into(),
        path: "o/r".into(),
        web: "https://github.com".into(),
    };
    tab.forge_remotes.push(("origin".into(), hosting));
    tab.take_forge_selection(true, ctx);
}

fn pull_request(sha: String) -> PullRequest {
    PullRequest {
        number: 8,
        title: String::new(),
        branch: "topic".into(),
        base: "main".into(),
        base_oid: String::new(),
        head_repo: None,
        from_fork: false,
        sha,
        author: String::new(),
        url: String::new(),
        draft: false,
    }
}

/// A stash, at place 0 of the stash list.
fn with_stash(tab: &mut RepoTab) {
    tab.stashes.push(git::Stash {
        name: "stash@{0}".into(),
        hash: "5".repeat(40),
        base: "d".repeat(40),
        message: "saved".into(),
        author: String::new(),
        email: String::new(),
        time: 0,
        date: String::new(),
    });
}

fn rebase_commit() -> git::RebaseCommit {
    git::RebaseCommit {
        hash: "f".repeat(40),
        author: String::new(),
        email: String::new(),
        summary: "s".into(),
        message: "s".into(),
        merge: false,
    }
}

#[path = "central_area_table.rs"]
mod table;

#[test]
fn each_page_closes_the_pages_it_always_closed() -> Result<(), String> {
    let ctx = egui::Context::default();
    let mut failures = Vec::new();
    for row in table::ROWS {
        let mut tab = every_page_open(&ctx, row.conflict)?;
        let before = open_pages(&tab);
        (row.entry)(&mut tab, &ctx);
        let after = open_pages(&tab);
        let closed: BTreeSet<_> = before.difference(&after).copied().collect();
        let expected: BTreeSet<_> = row
            .closes
            .iter()
            .flat_map(|s| s.split_whitespace())
            .collect();
        if closed != expected {
            failures.push(format!(
                "{}: closed {closed:?}, pinned {expected:?}",
                row.name
            ));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

#[test]
fn the_fixture_has_every_page_open() -> Result<(), String> {
    let ctx = egui::Context::default();
    let tab = every_page_open(&ctx, true)?;
    assert_eq!(open_pages(&tab).len(), 18);
    Ok(())
}
