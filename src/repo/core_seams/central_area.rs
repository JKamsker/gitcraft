//! One transition for "a page takes the big area" (#194). The page that opens is named by a
//! [`CentralPage`], and its row of the table below says which of the other pages it closes,
//! with each opener's old exceptions kept: going back to the graph keeps a conflicted file's
//! diff, the file view closes only the tour, a diff and a conflict, and so on. Before some
//! actions the action layer also closes the lenses (`prepare_repo_action`).
//! `central_area_tests.rs` pins what each opener closes.

use super::RepoTab;

/// The page that takes the big area (or the graph it goes back to), named by what opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::repo) enum CentralPage {
    /// The graph again: a commit, branch, stash or link selected.
    Graph,
    /// The graph at the details of a commit (a backlink), without a diff or a comparison.
    CommitChanges,
    /// The graph at a pull request's branch, compared with its base.
    PrComparison,
    /// The changes row of the graph, to write a first commit (from the guide).
    Changes,
    Doctor,
    Insights,
    /// Two versions of a series of commits (range-diff).
    Versions,
    Bakeoff,
    /// The builds of a commit, the forge's or local. Over the doctor, which closes: the
    /// toolbar's wrench says what shows.
    Ci,
    /// A pull request's page.
    Pr,
    Tour,
    /// The activity calendar or contributors.
    Activity,
    Timeline,
    /// The reflog over the graph.
    Reflog,
    /// The graph at a commit picked in the reflog, which stays over it. Its diff is the
    /// graph selection's to keep or close.
    ReflogEntry,
    /// The changes as one review document, over the page they were opened from.
    ReviewDocument,
    /// A line of code a storyboard card points at, shown by the file view that opens next.
    StoryCode,
    /// No page: the tab follows another forge (or none), whose pages these were not. The
    /// comparison and the diff go only when they were a pull request's.
    OtherForge,
    /// A comparison of files (migration, code moves, lens, matrix).
    FileComparison,
    /// A file's history, blame or contents, or the history of some of its lines.
    FileView,
    Diff,
    /// The interactive rebase editor.
    Rebase,
    /// An editor that splits a commit, moves changes between commits or distributes fixes. It
    /// opens only while no conflict is being resolved.
    CommitEditor,
}

/// What a page closes, as a set.
#[derive(Clone, Copy)]
struct Closes(u16);

impl Closes {
    const DIFF: Self = Self(1);
    /// The diff, when it is shown over a pull request's or a commit's builds page: it was one
    /// of their files and goes with them, rather than staying below the graph. Not while a
    /// conflict is being resolved, which keeps the conflicted file's diff.
    const DIFF_OF_PAGE: Self = Self(1 << 1);
    const CONFLICT: Self = Self(1 << 2);
    const FILE_VIEW: Self = Self(1 << 3);
    const CI: Self = Self(1 << 4);
    const PR: Self = Self(1 << 5);
    const TOUR: Self = Self(1 << 6);
    const INSIGHTS: Self = Self(1 << 7);
    const VERSIONS: Self = Self(1 << 8);
    const DOCTOR: Self = Self(1 << 9);
    const BAKEOFF: Self = Self(1 << 10);
    const TIMELINE: Self = Self(1 << 11);
    const FILE_COMPARISON: Self = Self(1 << 12);
    /// The symbol biography, the line dossier and the review document.
    const LENSES: Self = Self(1 << 13);
    const COMPARE: Self = Self(1 << 14);

    const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// What going back to the graph closes.
    const GRAPH: Self = Self::FILE_COMPARISON
        .and(Self::TOUR)
        .and(Self::VERSIONS)
        .and(Self::INSIGHTS)
        .and(Self::DIFF_OF_PAGE)
        .and(Self::PR)
        .and(Self::CI)
        .and(Self::DOCTOR);
    /// The diff and the file view, the builds and the pull request.
    const FILES_AND_FORGE: Self = Self::DIFF.and(Self::FILE_VIEW).and(Self::CI).and(Self::PR);
}

impl CentralPage {
    /// The pages this one closes; any other stays open under it.
    const fn closes(self) -> Closes {
        match self {
            Self::Graph => Closes::GRAPH,
            Self::CommitChanges => Closes::GRAPH
                .and(Closes::DIFF)
                .and(Closes::FILE_VIEW)
                .and(Closes::COMPARE),
            Self::PrComparison => Closes::GRAPH
                .and(Closes::DIFF)
                .and(Closes::FILE_VIEW)
                .and(Closes::BAKEOFF),
            Self::Changes => Closes::PR.and(Closes::CI).and(Closes::COMPARE),
            Self::Doctor => Closes::FILES_AND_FORGE
                .and(Closes::TOUR)
                .and(Closes::INSIGHTS),
            Self::Insights => Closes::FILES_AND_FORGE
                .and(Closes::FILE_COMPARISON)
                .and(Closes::TOUR)
                .and(Closes::LENSES)
                .and(Closes::VERSIONS)
                .and(Closes::TIMELINE)
                .and(Closes::DOCTOR)
                .and(Closes::BAKEOFF),
            Self::Versions => Closes::DIFF.and(Closes::FILE_VIEW).and(Closes::CI),
            Self::Bakeoff | Self::Tour | Self::Activity | Self::Reflog => Closes::FILES_AND_FORGE,
            Self::ReflogEntry => Closes::FILE_VIEW
                .and(Closes::CI)
                .and(Closes::PR)
                .and(Closes::COMPARE),
            Self::ReviewDocument | Self::StoryCode => Closes::LENSES.and(Closes::FILE_COMPARISON),
            Self::OtherForge => Closes::CI.and(Closes::PR).and(Closes::VERSIONS),
            Self::Ci => Closes::DIFF
                .and(Closes::FILE_VIEW)
                .and(Closes::TOUR)
                .and(Closes::DOCTOR)
                .and(Closes::BAKEOFF),
            Self::Pr => Closes::FILES_AND_FORGE
                .and(Closes::TOUR)
                .and(Closes::COMPARE)
                .and(Closes::VERSIONS)
                .and(Closes::DOCTOR)
                .and(Closes::BAKEOFF),
            Self::Timeline => Closes::FILES_AND_FORGE.and(Closes::TOUR),
            Self::FileComparison => Closes::FILES_AND_FORGE
                .and(Closes::FILE_COMPARISON)
                .and(Closes::TOUR)
                .and(Closes::VERSIONS)
                .and(Closes::INSIGHTS),
            Self::FileView => Closes::TOUR.and(Closes::DIFF).and(Closes::CONFLICT),
            Self::Diff => Closes::TOUR,
            Self::Rebase => Closes::DIFF.and(Closes::FILE_VIEW).and(Closes::CONFLICT),
            Self::CommitEditor => Closes::DIFF.and(Closes::FILE_VIEW),
        }
    }
}

/// Closes one page (or the states laid over the big area).
type Close = fn(&mut RepoTab);

/// How each page closes, in this order.
const CLOSING: [(Closes, Close); 14] = [
    (Closes::CONFLICT, |tab| tab.conflict = None),
    (Closes::FILE_VIEW, |tab| tab.file_view = None),
    (Closes::CI, |tab| tab.ci_view = None),
    (Closes::PR, RepoTab::close_pr),
    (Closes::TOUR, |tab| tab.tour = None),
    (Closes::INSIGHTS, |tab| tab.insights = None),
    (Closes::VERSIONS, |tab| tab.versions.view = None),
    (Closes::DOCTOR, |tab| tab.doctor = None),
    (Closes::BAKEOFF, |tab| tab.bakeoff.view = None),
    (Closes::TIMELINE, |tab| tab.timeline_view = None),
    (Closes::FILE_COMPARISON, |tab| tab.file_comparison = None),
    (Closes::LENSES, |tab| {
        tab.symbols.close();
        tab.dossier.close();
        tab.review_document.open = false;
    }),
    (Closes::COMPARE, |tab| tab.compare = None),
    (Closes::DIFF, |tab| tab.diff = None),
];

impl RepoTab {
    /// `page` takes the big area: closes the pages it covers (see [`CentralPage`]). The caller
    /// checked the editors that refuse it, and opens `page` itself.
    pub(in crate::repo) fn take_central_area(&mut self, page: CentralPage) {
        let mut closes = page.closes();
        // Decided before the pull request and the builds close.
        if closes.has(Closes::DIFF_OF_PAGE)
            && (self.pr_view.is_some() || self.ci_view.is_some())
            && self.conflict.is_none()
        {
            closes = closes.and(Closes::DIFF);
        }
        for (closed, close) in CLOSING {
            if closes.has(closed) {
                close(self);
            }
        }
    }
}
