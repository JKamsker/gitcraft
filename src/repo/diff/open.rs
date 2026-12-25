//! The diff open in the tab: what it is of, the answers read for it, and where it is
//! scrolled (#194). The diff feature owns it. Others close it, scroll it to a line, or put
//! their marks in its gutter through the methods here; opening one goes through
//! `RepoTab::open_diff`.

use std::time::Instant;

use super::{DiffData, DiffLine, Kind, Place, TextSel};
use super::{annotations, coverage, encrypted, findings, moved_view, rendered, rich, structural};
use crate::git;
use crate::repo::file_text::FileText;
use crate::repo::{DiffKey, RepoTab};

pub(crate) struct DiffView {
    pub(in crate::repo) presentation_generation: u64,
    pub(in crate::repo) key: DiffKey,
    pub(in crate::repo) data: Option<Result<DiffData, String>>,
    /// Changed lines clicked, to stage, unstage or discard only those.
    pub(in crate::repo) chosen: std::collections::BTreeSet<usize>,
    /// The last line clicked, where a Shift+click range starts.
    pub(in crate::repo) anchor: Option<usize>,
    /// Text selected by dragging over the lines, to copy.
    pub(in crate::repo) text_sel: Option<TextSel>,
    /// The whole file, read when the diff is switched to it.
    pub(in crate::repo) file: Option<Result<FileText, String>>,
    /// A Markdown file rendered, read when the diff is switched to that.
    pub(in crate::repo) rendered: Option<Result<rendered::RenderedMd, String>>,
    /// Which reading of the rendered Markdown is the latest: an older one arriving last is
    /// dropped.
    pub(in crate::repo) rendered_load: u64,
    /// The diff read as a rich view, when one is on.
    pub(in crate::repo) rich: Option<(rich::RichKind, Result<rich::Rich, String>)>,
    /// Which reading of the rich view is the latest.
    pub(in crate::repo) rich_load: u64,
    /// What the rich view keeps between frames.
    pub(in crate::repo) rich_state: rich::RichState,
    pub(in crate::repo) structural: structural::State,
    pub(in crate::repo) encrypted: encrypted::State,
    /// What the rendered Markdown keeps between frames.
    pub(in crate::repo) markdown: egui_commonmark::CommonMarkCache,
    /// How far the lines were scrolled down last frame.
    pub(in crate::repo) scroll: f32,
    /// A change (by its place among the changes) to scroll to on the next frame.
    pub(in crate::repo) jump: Option<usize>,
    /// The change jumped to last, and the scroll offset that left.
    pub(in crate::repo) at_change: Option<(usize, f32)>,
    pub(in crate::repo) keyboard_hunk: Option<usize>,
    /// A line (by its index in the diff) to scroll to on the next frame.
    pub(in crate::repo) jump_line: Option<usize>,
    pub(in crate::repo) pending_line_target: Option<(Option<u32>, Option<u32>)>,
    /// A line (old side or not, its number) to scroll to once the diff is read.
    pub(in crate::repo) pending_line: Option<(bool, u32)>,
    /// The moved block whose two places are shown together.
    pub(in crate::repo) moved: Option<moved_view::Opened>,
    /// Unchanged lines opened from their folds (by their number on the new side), opened again
    /// when the diff is read again.
    pub(in crate::repo) revealed: std::collections::BTreeSet<u32>,
    /// Lines commented on (old side or not, number) whose fold was opened for them already.
    pub(in crate::repo) auto_opened: std::collections::BTreeSet<(bool, u32)>,
    /// The latest read of this diff: only its answer is shown, so a slower answer to an older
    /// read (before the whitespace or whole-file setting changed…) can't replace it.
    pub(in crate::repo) request: u64,
    pub(in crate::repo) data_request: u64,
    /// When the diff was opened, and whether it has been shown since: for the timing log.
    pub(in crate::repo) opened: Instant,
    pub(in crate::repo) shown_once: bool,
    /// Opened from the history of some lines: only the part of the commit's diff that changed
    /// these lines of the file (as they are in the commit).
    pub(in crate::repo) lines: Option<Vec<git::LineRange>>,
    /// A folded file's lines (a lockfile…) were opened.
    pub(in crate::repo) unfolded: bool,
    pub(in crate::repo) svg_source: bool,
    pub(in crate::repo) wrap_offsets: Option<std::sync::Arc<Vec<f32>>>,
    /// Where the view was when the diff was asked for again another way (another algorithm):
    /// put back at the top once the new reading arrives.
    pub(in crate::repo) keep_place: Option<Place>,
    /// That place, once the new reading is in: put back at the top in the layout shown then.
    pub(in crate::repo) restore: Option<Place>,
    /// The algorithm the diff was last asked for with (`None`: git's default).
    pub(in crate::repo) algorithm: Option<git::DiffAlgorithm>,
    /// The diff is being read again with another algorithm: the lines shown are still the
    /// old pairing.
    pub(in crate::repo) repairing: bool,
    /// A scroll offset to go to on the next frame.
    pub(in crate::repo) scroll_to: Option<f32>,
    /// The test coverage marks of its changed lines, once read (see [`coverage`]).
    pub(in crate::repo) coverage: coverage::Overlay,
    /// The SonarQube findings of the file, when they are on.
    pub(in crate::repo) findings: findings::Overlay,
    /// What the repository's own analyzers say of it, when that is on.
    pub(in crate::repo) annotations: annotations::Overlay,
}

/// The index of line `n` of the old side (`old`) or the new one among `lines`, or of the line
/// numbered nearest to it when that one isn't shown.
fn line_at(lines: &[DiffLine], (old, n): (bool, u32)) -> Option<usize> {
    let number = |l: &DiffLine| {
        if old {
            l.old
        } else if l.kind == Kind::Del {
            None
        } else {
            l.new
        }
    };
    lines.iter().position(|l| number(l) == Some(n)).or_else(|| {
        lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| Some((number(l)?.abs_diff(n), i)))
            .min()
            .map(|(_, i)| i)
    })
}

/// Numbers the diff reads of every tab, so no two diffs ever wait for the same number.
static DIFF_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl DiffView {
    pub(in crate::repo) fn new(key: DiffKey) -> Self {
        Self {
            presentation_generation: crate::i18n::generation(),
            key,
            data: None,
            chosen: Default::default(),
            anchor: None,
            text_sel: None,
            file: None,
            rendered: None,
            rendered_load: 0,
            rich: None,
            rich_load: 0,
            rich_state: Default::default(),
            structural: Default::default(),
            encrypted: Default::default(),
            markdown: Default::default(),
            scroll: 0.0,
            jump: None,
            at_change: None,
            keyboard_hunk: None,
            jump_line: None,
            pending_line_target: None,
            pending_line: None,
            moved: None,
            revealed: Default::default(),
            auto_opened: Default::default(),
            request: 0,
            data_request: 0,
            opened: Instant::now(),
            shown_once: false,
            lines: None,
            unfolded: false,
            svg_source: false,
            wrap_offsets: None,
            keep_place: None,
            restore: None,
            algorithm: None,
            repairing: false,
            scroll_to: None,
            coverage: Default::default(),
            findings: Default::default(),
            annotations: Default::default(),
        }
    }

    /// Numbers a new read of this diff; from now on only its answer is shown.
    pub(in crate::repo) fn next_request(&mut self) -> u64 {
        self.encrypted.close();
        self.request = DIFF_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        self.request
    }

    /// Shows the answer to the read numbered `request`, unless a newer read was made since.
    pub(in crate::repo) fn arrived(&mut self, request: u64, result: Result<DiffData, String>) {
        if request != self.request {
            crate::timing::log(format_args!(
                "diff#{request} dropped: diff#{} was asked for since",
                self.request
            ));
            return;
        }
        let first = !std::mem::replace(&mut self.shown_once, true);
        crate::timing::log(format_args!(
            "diff#{request} {}{}",
            if result.is_ok() { "shown" } else { "failed" },
            if first {
                format!(
                    ", {} after the diff was opened",
                    crate::timing::ms(self.opened.elapsed())
                )
            } else {
                String::new()
            }
        ));
        self.data_request = request;
        self.keyboard_hunk = None;
        self.repairing = false;
        if result.is_ok() {
            self.restore = self.keep_place.take();
        }
        // The moved block shown stays open while the diff read again still has it.
        let place = match (&self.data, &self.moved) {
            (Some(Ok(data)), Some(open)) => moved_view::Opened::place(data, open.block),
            _ => None,
        };
        self.data_request = request;
        self.data = Some(result);
        // The lines may have moved.
        self.chosen.clear();
        self.anchor = None;
        self.text_sel = None;
        self.at_change = None;
        self.jump_line = None;
        if let (Some(at), Some(Ok(data))) = (self.pending_line.take(), &self.data) {
            self.jump_line = line_at(&data.lines, at);
        }
        // The blocks are found again, numbered anew.
        self.moved = None;
        self.reopen();
        if let Some((old, new)) = self.pending_line_target.take()
            && let Some(Ok(data)) = &self.data
        {
            self.jump_line = data.lines.iter().position(|l| {
                if let Some(n) = new {
                    l.kind != Kind::Del && l.new == Some(n)
                } else {
                    old.is_some() && l.old == old
                }
            });
        }
        self.moved = match (&self.data, place) {
            (Some(Ok(data)), Some(place)) => (0..data.moves.blocks.len())
                .find(|&b| moved_view::Opened::place(data, b) == Some(place))
                .and_then(|b| moved_view::Opened::new(data, b)),
            _ => None,
        };
    }

    /// Shows the whole file read along with the read numbered `request`, unless a newer read
    /// was made since.
    pub(in crate::repo) fn file_arrived(&mut self, request: u64, result: Result<FileText, String>) {
        if request == self.request {
            self.file = Some(result);
        }
    }

    /// Shows the Markdown rendered read along with the read numbered `request`, unless a newer
    /// read was made since.
    pub(in crate::repo) fn rendered_arrived(
        &mut self,
        (request, load): (u64, u64),
        result: Result<rendered::RenderedMd, String>,
        ctx: &egui::Context,
    ) {
        if request == self.request && load == self.rendered_load {
            if let Ok(md) = &result {
                rendered::include_images(ctx, md);
            }
            self.rendered = Some(result);
        }
    }
}

/// What a feature that marks the lines of the open diff sees of it: the lines as read, and
/// the gutters to fill.
pub(in crate::repo) struct Marks<'a> {
    pub(in crate::repo) key: &'a DiffKey,
    pub(in crate::repo) data: &'a DiffData,
    /// The read `data` is of, which marks go with.
    pub(in crate::repo) reading: u64,
    pub(in crate::repo) coverage: &'a mut coverage::Overlay,
    pub(in crate::repo) findings: &'a mut findings::Overlay,
}

impl RepoTab {
    /// Closes the diff, whatever takes its place.
    pub(in crate::repo) fn close_diff(&mut self) {
        self.diff = None;
    }

    /// Scrolls the diff of `key`, when it is the one open, to line `at` (of the old side or
    /// not, its number): now, or once it is read.
    pub(in crate::repo) fn jump_in_diff(&mut self, key: &DiffKey, at: (bool, u32)) {
        let Some(view) = self.diff.as_mut().filter(|view| view.key == *key) else {
            return;
        };
        match &view.data {
            Some(Ok(data)) => view.jump_line = line_at(&data.lines, at),
            Some(Err(_)) => {}
            None => view.pending_line = Some(at),
        }
    }

    /// Lets go of the lines picked in the diff: what they were picked for is being done.
    pub(in crate::repo) fn unpick_diff_lines(&mut self) {
        if let Some(view) = &mut self.diff {
            view.chosen.clear();
            view.anchor = None;
        }
    }

    /// The open diff's gutters, once its lines are read.
    pub(in crate::repo) fn diff_marks(&mut self) -> Option<Marks<'_>> {
        let view = self.diff.as_mut()?;
        let Some(Ok(data)) = &view.data else {
            return None;
        };
        Some(Marks {
            key: &view.key,
            data,
            reading: view.data_request,
            coverage: &mut view.coverage,
            findings: &mut view.findings,
        })
    }

    /// The coverage read for the diff of `key`, unless another one is open by now.
    pub(in crate::repo) fn coverage_arrived(
        &mut self,
        key: &DiffKey,
        ticket: u64,
        result: Result<Option<std::sync::Arc<coverage::Gutter>>, String>,
    ) {
        if let Some(view) = self.diff.as_mut().filter(|view| view.key == *key) {
            view.coverage.accept(ticket, result);
        }
    }

    /// The findings placed for the diff of `key`, unless another one is open by now.
    pub(in crate::repo) fn findings_arrived(
        &mut self,
        key: &DiffKey,
        ticket: u64,
        result: Result<findings::Status, String>,
    ) {
        if let Some(view) = self.diff.as_mut().filter(|view| view.key == *key) {
            view.findings.accept(ticket, result);
        }
    }

    /// The findings shown are out of date: the diff asks for them again.
    pub(in crate::repo) fn forget_diff_findings(&mut self) {
        if let Some(view) = &mut self.diff {
            view.findings.forget();
        }
    }

    /// The findings shown are of something else than is asked about now: they go at once.
    pub(in crate::repo) fn drop_diff_findings(&mut self) {
        if let Some(view) = &mut self.diff {
            view.findings = findings::Overlay::default();
        }
    }
}
