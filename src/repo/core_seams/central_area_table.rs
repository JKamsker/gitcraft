//! The pinned rows: each entry point that opens a page in the big area (or goes back to the
//! graph), and what it closes of the pages open before. Refused openings are listed where an
//! editor in the way still closes something. Some actions close the lenses (symbols, dossier,
//! review document, file comparison) before their entry point runs, in `prepare_repo_action`.

use super::*;

/// The graph's own pages and what covers it, closed by whatever goes back to the graph: a diff
/// shown over a pull request or builds goes with them, unless a conflict is being resolved.
const GRAPH: &str = "file_comparison tour versions insights diff pr ci doctor";

/// Each row's `closes` lists page names separated by spaces.
pub(super) const ROWS: &[Row] = &[
    Row {
        name: "doctor",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::OpenDoctor(Section::Hooks), ctx),
        closes: &["diff file_view ci pr tour insights"],
    },
    Row {
        name: "doctor refused under a conflict",
        conflict: true,
        entry: |tab, ctx| tab.apply(Action::OpenDoctor(Section::Hooks), ctx),
        closes: &[],
    },
    Row {
        name: "insights",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::Insights(InsightsAct::Open(Kind::Impact)), ctx),
        closes: &[
            "file_comparison tour symbols dossier review_document",
            "diff file_view ci pr versions timeline doctor bakeoff",
        ],
    },
    Row {
        name: "versions",
        conflict: false,
        entry: |tab, ctx| {
            let labels = ("o".to_owned(), "n".to_owned());
            let series = |tip: &str| git::Series::new("base", tip);
            tab.open_versions("w".into(), labels, series("c"), series("d"), ctx);
        },
        closes: &["diff file_view ci"],
    },
    Row {
        name: "bake-off",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::Bake(BakeAct::Compare(Vec::new())), ctx),
        closes: &["pr ci diff file_view"],
    },
    Row {
        name: "bake-off over a conflict",
        conflict: true,
        entry: |tab, ctx| tab.apply(Action::Bake(BakeAct::Compare(Vec::new())), ctx),
        closes: &["pr ci diff file_view"],
    },
    Row {
        name: "builds",
        conflict: false,
        entry: |tab, ctx| {
            let sha = "c2".to_owned();
            tab.apply(Action::OpenCi { sha, run: None }, ctx);
        },
        closes: &[
            "bakeoff diff file_view tour doctor",
            "symbols dossier file_comparison",
        ],
    },
    Row {
        name: "builds refused under a conflict",
        conflict: true,
        entry: |tab, ctx| {
            // Not open under an editor with the doctor or a bake-off: closed first.
            tab.ci_view = None;
            let sha = "c2".to_owned();
            tab.apply(Action::OpenCi { sha, run: None }, ctx);
        },
        closes: &["ci", "bakeoff", "symbols dossier file_comparison"],
    },
    Row {
        name: "local builds",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::LocalCi(crate::repo::local_ci::Act::Open), ctx),
        closes: &["diff file_view tour doctor bakeoff"],
    },
    Row {
        name: "pull request",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::OpenPr(8), ctx),
        closes: &[
            "tour diff file_view compare versions ci doctor bakeoff",
            "symbols dossier file_comparison review_document",
        ],
    },
    Row {
        name: "pull request's branch",
        conflict: false,
        entry: |tab, ctx| {
            with_pr(tab);
            tab.apply(Action::SelectPr(9), ctx);
        },
        closes: &[GRAPH, "bakeoff file_view", "review_document"],
    },
    Row {
        name: "tour",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::OpenTour, ctx),
        closes: &["diff file_view ci pr"],
    },
    Row {
        name: "activity",
        conflict: false,
        entry: |tab, ctx| tab.open_activity(ActivityPage::Contributors, ctx),
        closes: &["diff file_view ci pr"],
    },
    Row {
        name: "timeline",
        conflict: false,
        entry: |tab, ctx| {
            tab.timeline_view = None;
            tab.apply(Action::ToggleTimeline, ctx);
        },
        closes: &["diff file_view ci pr tour"],
    },
    Row {
        name: "reflog",
        conflict: false,
        entry: |tab, ctx| {
            tab.apply(
                Action::Reflog(ReflogAct::Show(Source::Ref("HEAD".into()))),
                ctx,
            )
        },
        closes: &["pr ci file_view diff"],
    },
    Row {
        name: "reflog entry in the graph",
        conflict: false,
        entry: |tab, ctx| {
            with_rows(tab);
            tab.index.insert("d".repeat(40), 0);
            tab.reflog = Some(ReflogView::listing(&"d".repeat(40)));
            tab.apply(Action::Reflog(ReflogAct::Select(0)), ctx);
        },
        closes: &["pr ci compare file_view diff"],
    },
    Row {
        name: "reflog entry not in the graph",
        conflict: false,
        entry: |tab, ctx| {
            tab.reflog = Some(ReflogView::listing(&"6".repeat(40)));
            tab.apply(Action::Reflog(ReflogAct::Select(0)), ctx);
        },
        closes: &["pr ci compare file_view diff"],
    },
    Row {
        name: "reflog entry not in the graph, over a conflict",
        conflict: true,
        entry: |tab, ctx| {
            tab.reflog = Some(ReflogView::listing(&"6".repeat(40)));
            tab.apply(Action::Reflog(ReflogAct::Select(0)), ctx);
        },
        closes: &["pr ci compare file_view diff"],
    },
    Row {
        name: "another forge selected",
        conflict: false,
        entry: with_other_forge,
        closes: &["pr ci versions diff"],
    },
    Row {
        // The setup itself closes the pull request: what is pinned is that the diff stays.
        name: "another forge selected, no pull request shown",
        conflict: false,
        entry: |tab, ctx| {
            tab.pr_view = None;
            with_other_forge(tab, ctx);
        },
        closes: &["pr ci versions"],
    },
    Row {
        // What is compared is a pull request's head: it goes, and the diff opened from it.
        name: "another forge selected while a pull request is compared",
        conflict: false,
        entry: |tab, ctx| {
            tab.pr_view = None;
            let head = "8".repeat(40);
            if let Some(compare) = &mut tab.compare {
                compare.target = Some(head.clone());
            }
            tab.prs.show(vec![pull_request(head)]);
            with_other_forge(tab, ctx);
        },
        closes: &["pr ci versions compare diff"],
    },
    Row {
        name: "a commit editor",
        conflict: false,
        entry: |tab, _| tab.take_central_area(crate::repo::navigate::CentralPage::CommitEditor),
        closes: &["diff file_view"],
    },
    Row {
        name: "review document",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::Review(ReviewAct::Open(ReviewSource::Working)), ctx),
        closes: &["file_comparison symbols dossier"],
    },
    Row {
        name: "review document refused under a conflict",
        conflict: true,
        entry: |tab, ctx| tab.apply(Action::Review(ReviewAct::Open(ReviewSource::Working)), ctx),
        closes: &[],
    },
    Row {
        name: "storyboard's code",
        conflict: true,
        entry: |tab, ctx| {
            let (commit, path, line) = ("7".repeat(40), "b.txt".to_owned(), 3);
            tab.apply(
                Action::Story(StoryAct::OpenCode { commit, path, line }),
                ctx,
            );
        },
        closes: &[
            "review_document dossier symbols file_comparison",
            "tour diff conflict",
        ],
    },
    Row {
        name: "file comparison",
        conflict: false,
        entry: |tab, ctx| {
            tab.apply(
                Action::Comparison(ComparisonAct::Open(LensPage::Matrix)),
                ctx,
            )
        },
        closes: &["tour versions insights diff pr ci file_view"],
    },
    Row {
        name: "file view",
        conflict: true,
        entry: |tab, ctx| {
            let (path, rev, tab_) = ("b.txt".to_owned(), None, FileTab::History);
            tab.apply(
                Action::FileView(FileViewAct::Open {
                    path,
                    rev,
                    tab: tab_,
                }),
                ctx,
            );
        },
        closes: &[
            "tour diff conflict",
            "symbols dossier file_comparison review_document",
        ],
    },
    Row {
        name: "line history",
        conflict: true,
        entry: |tab, ctx| {
            let (path, at, range) = ("b.txt".to_owned(), git::LinesAt::WorkTree, (1, 2));
            tab.apply(
                Action::FileView(FileViewAct::LineHistory { path, at, range }),
                ctx,
            );
        },
        closes: &["tour diff conflict"],
    },
    Row {
        name: "diff",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::OpenDiff(commit_diff("b.txt")), ctx),
        closes: &["tour", "symbols dossier file_comparison review_document"],
    },
    Row {
        name: "rebase editor",
        conflict: true,
        entry: |tab, _| {
            let request = tab.rebase_commits_request;
            tab.open_rebase(request, "o".into(), "l".into(), Ok(vec![rebase_commit()]));
        },
        closes: &["diff conflict file_view"],
    },
    // No stash at place 3: only the way back to the graph, before `select_stash` finds none.
    Row {
        name: "stash",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::SelectStash(3), ctx),
        closes: &[GRAPH, "review_document"],
    },
    Row {
        name: "stash over a conflict",
        conflict: true,
        entry: |tab, ctx| tab.apply(Action::SelectStash(3), ctx),
        closes: &[
            "file_comparison tour versions insights pr ci doctor",
            "review_document",
        ],
    },
    Row {
        name: "stash selected",
        conflict: false,
        entry: |tab, ctx| {
            with_stash(tab);
            tab.apply(Action::SelectStash(0), ctx);
        },
        closes: &[GRAPH, "review_document file_view compare"],
    },
    Row {
        name: "stash selected over a conflict",
        conflict: true,
        entry: |tab, ctx| {
            with_stash(tab);
            tab.apply(Action::SelectStash(0), ctx);
        },
        closes: &[GRAPH, "review_document file_view compare conflict"],
    },
    Row {
        name: "commit link",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::SelectHash("1".repeat(40)), ctx),
        closes: &[GRAPH, "review_document"],
    },
    Row {
        name: "branch",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::SelectBranch("2".repeat(40)), ctx),
        closes: &[GRAPH, "review_document"],
    },
    Row {
        name: "graph row",
        conflict: false,
        entry: |tab, ctx| {
            with_rows(tab);
            tab.apply(Action::Select(0), ctx);
        },
        closes: &[GRAPH, "file_view compare", "review_document"],
    },
    Row {
        name: "commit's changes",
        conflict: false,
        entry: |tab, ctx| tab.apply(Action::OpenCommitChanges("3".repeat(40)), ctx),
        closes: &[GRAPH, "file_view compare", "symbols dossier"],
    },
    Row {
        name: "first commit (guide)",
        conflict: false,
        entry: |tab, ctx| {
            with_rows(tab);
            tab.apply(Action::Guide(GuideAct::StartCommit), ctx);
        },
        closes: &["pr ci compare file_view diff"],
    },
];
