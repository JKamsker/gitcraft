//! Test coverage in the gutter of the diff (#173 item 8), opt-in: each changed line of the new
//! side marked covered, uncovered or unknown, as the repository's coverage report says. What
//! the report says is read and judged in the background by the Insights coverage map's own
//! logic (`repo::insights::coverage`); here it is only shown. A report that isn't of the
//! diff's revision is never applied: its lines show unknown, under a conspicuous chip that
//! says why. A staged diff's lines are of the index: a report whose `.sha` records the staged
//! tree tested (`tree <id>`) applies to them while the index holds exactly that tree, and goes
//! stale once anything is staged again. No report: no marks, and no chip unless CI may have one
//! for the commit ([`import`]).

mod import;
pub(in crate::repo) use import::Import;

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::{DiffData, Kind};
use crate::repo::diff::DiffAct;
use crate::repo::{Action, DiffKey, DiffView, RepoTab, widgets};
use crate::settings::Settings;
use crate::theme::Tokens;

/// What the coverage gutter is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CoverageAct {
    /// Show the marks in diffs, or stop (the setting).
    Toggle,
    /// Read what the report says of the diff shown.
    Load,
    /// Get the report CI uploaded for the commit shown; from this artifact, from now on.
    Import(Option<String>),
}

/// What is known of a changed line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Mark {
    /// It ran, so many times.
    Covered(u64),
    Uncovered,
    /// No current evidence: the report doesn't match the revision, or doesn't have the file.
    Unknown,
}

/// How far the report can be trusted for the diff's revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) enum Trust {
    /// Its `.sha` records the revision shown (for uncommitted changes: HEAD, edits older).
    Current,
    /// Its `.sha` records another commit.
    Other(String),
    /// Of HEAD, but files changed after it was written.
    EditedAfter,
    /// Of HEAD; whether it includes the uncommitted edits can't be told.
    Undetermined,
    /// The staged file isn't the working tree's, which is what was measured.
    IndexDiffers,
    /// No `.sha` beside it records the commit tested.
    NoRevision,
    /// It came from a pull request's CI run, which tests the merge with the base, and no
    /// `.sha` records the commit.
    MergeRun,
    /// Its `.sha` records the staged tree (this id) the index holds: current for staged lines.
    StagedTree(String),
    /// Its `.sha` records a staged tree (this id) the index doesn't hold: staged again since.
    Restaged(String),
    /// Its `.sha` records only a staged tree (this id), which says nothing of other revisions.
    StagedOnly(String),
}

/// The marks of a diff and what they rest on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::repo) struct Gutter {
    /// The report, as found (relative to the repository).
    pub(in crate::repo) report: String,
    /// The revision the diff's new side is of (HEAD for uncommitted changes).
    pub(in crate::repo) sha: String,
    pub(in crate::repo) trust: Trust,
    /// It was got from CI.
    pub(in crate::repo) ci: bool,
    /// By line number on the new side; a changed line not here isn't executable.
    pub(in crate::repo) marks: HashMap<u32, Mark>,
}

/// Numbers each read of a gutter, so only the latest read's answer is taken.
static TICKETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The gutter of the diff open: read again for every reading of the diff (a refresh after a
/// commit, a checkout or an edit), since whether the report is current can change while the
/// diff's own lines don't.
#[derive(Default)]
pub(in crate::repo) struct Overlay {
    /// The reading of the diff (`DiffView::data_request`) it was asked for.
    asked: Option<u64>,
    /// That reading's source hash: what the marks' line numbers are of.
    source: Option<u64>,
    /// The read whose answer is awaited.
    ticket: u64,
    /// The answer: `Ok(None)` when there is no report.
    gutter: Option<Result<Option<Arc<Gutter>>, String>>,
    /// The gutter shown is the previous read's, kept while it is read again: its marks show
    /// unknown until the answer, so no verdict is shown that may no longer hold.
    pending: bool,
    /// Getting the report from CI, for the commit shown.
    import: Option<Import>,
}

impl Overlay {
    /// The gutter read, if there is one.
    fn gutter(&self) -> Option<&Gutter> {
        match &self.gutter {
            Some(Ok(Some(g))) => Some(g),
            _ => None,
        }
    }

    /// The mark of line `i` of the diff: what the report says of an added line, unknown
    /// while it is read again.
    pub(super) fn mark(&self, data: &DiffData, i: usize) -> Option<Mark> {
        let line = data.lines.get(i).filter(|l| l.kind == Kind::Add)?;
        let mark = self.gutter()?.marks.get(&line.new?).copied()?;
        Some(if self.pending { Mark::Unknown } else { mark })
    }

    /// Forgets what was read once the marks are off, so they are read afresh when turned on
    /// again, however that is done (the switch, the palette, the settings).
    pub(super) fn sync(&mut self, on: bool) {
        if !on && self.asked.is_some() {
            *self = Self::default();
        }
    }

    /// Starts a read for `reading` of the diff, whose text hashes to `source` and whose new
    /// side is of commit `revision` as far as the tab knows (HEAD for uncommitted changes);
    /// returns its ticket. The gutter shown so far is kept, pending, only while it is of the
    /// same lines at the same revision; otherwise nothing shows until the answer.
    pub(in crate::repo) fn begin(&mut self, reading: u64, source: u64, revision: &str) -> u64 {
        let ticket = TICKETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let same = self.source == Some(source);
        let kept = self.gutter.take().filter(|answer| {
            same && matches!(answer, Ok(Some(g))
                if revision.len() >= 7 && g.sha.eq_ignore_ascii_case(revision))
        });
        *self = Self {
            asked: Some(reading),
            source: Some(source),
            ticket,
            pending: kept.is_some(),
            gutter: kept,
            import: self.import.take(),
        };
        ticket
    }

    /// Takes the answer of read `ticket`, unless a later read (or the toggle) replaced it.
    pub(in crate::repo) fn accept(
        &mut self,
        ticket: u64,
        answer: Result<Option<Arc<Gutter>>, String>,
    ) {
        if self.ticket == ticket {
            self.gutter = Some(answer);
            self.pending = false;
        }
    }
}

/// The diffs whose new side a report can be about: not a merge's own resolution, not a
/// conflict (it has no single new side).
pub(super) fn applies(key: &DiffKey) -> bool {
    match key {
        DiffKey::Commit { .. } | DiffKey::Range { .. } => true,
        DiffKey::Work(f) => f.area != crate::git::Area::Conflicted,
        DiffKey::Remerge { .. } => false,
    }
}

/// Asks for the gutter when it is on and not read for this reading of the diff yet.
pub(super) fn request(view: &DiffView, on: bool, acts: &mut Vec<Action>) {
    if on
        && matches!(view.data, Some(Ok(_)))
        && applies(&view.key)
        && view.coverage.asked != Some(view.data_request)
    {
        acts.push(Action::Diff(DiffAct::Coverage(CoverageAct::Load)));
    }
}

impl RepoTab {
    /// Turns the coverage marks on or off in every diff.
    pub(in crate::repo) fn toggle_diff_coverage(&mut self, ctx: &egui::Context) {
        let mut settings = Settings::get(ctx);
        settings.diff_coverage = !settings.diff_coverage;
        settings.set(ctx);
        if let Some(view) = &mut self.diff {
            // Read again when next shown: the report may have changed meanwhile.
            view.coverage.sync(false);
        }
    }
}

/// The diff header's switch, laid out right to left.
pub(super) fn control(ui: &mut Ui, t: &Tokens, acts: &mut Vec<Action>) {
    let on = Settings::get(ui.ctx()).diff_coverage;
    let b = crate::icons::small_button(
        ui,
        "flask-conical",
        crate::i18n::text(if on {
            "diff-coverage-hide"
        } else {
            "diff-coverage-show"
        }),
    );
    if on {
        widgets::active_underline(ui, b.rect, t.accent);
    }
    if b.clicked() {
        acts.push(Action::Diff(DiffAct::Coverage(CoverageAct::Toggle)));
    }
}

/// What a mark says, in words: its tooltip and accessible name.
pub(super) fn mark_text(mark: Mark) -> String {
    match mark {
        Mark::Covered(hits) => crate::i18n::message(
            "diff-coverage-mark-covered",
            &[("hits", crate::i18n::Value::from(hits))],
        ),
        Mark::Uncovered => crate::i18n::text("diff-coverage-mark-uncovered").to_owned(),
        Mark::Unknown => crate::i18n::text("diff-coverage-mark-unknown").to_owned(),
    }
}

/// The bar of a mark on the line `rect`, whose numbers end at `right`.
fn bar(rect: Rect, right: f32) -> Rect {
    Rect::from_min_size(
        pos2(right - 5.0, rect.top() + 2.0),
        vec2(3.0, rect.height() - 4.0),
    )
}

/// Where hovering says what the mark means.
pub(super) fn hover_area(rect: Rect, right: f32) -> Rect {
    bar(rect, right).expand2(vec2(3.0, 0.0))
}

/// Paints `mark` as a bar ending at `right` (the edge of the numbers) on the line `rect`:
/// filled green when covered, filled red when not, hollow when unknown.
pub(super) fn paint_mark(ui: &mut Ui, rect: Rect, right: f32, mark: Mark, i: usize) {
    let t = Tokens::get(ui.ctx());
    let bar = bar(rect, right);
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    match mark {
        Mark::Covered(_) => {
            painter.rect_filled(bar, 1.0, t.success);
        }
        Mark::Uncovered => {
            painter.rect_filled(bar, 1.0, t.danger);
        }
        Mark::Unknown => {
            painter.rect_stroke(
                bar,
                1.0,
                Stroke::new(1.0, t.text_faint),
                egui::StrokeKind::Inside,
            );
        }
    }
    let resp = ui
        .interact(
            hover_area(rect, right),
            ui.id().with(("diff_coverage", i)),
            Sense::hover(),
        )
        .on_hover_text(mark_text(mark));
    crate::a11y::a11y(&resp, egui::WidgetType::Label, || mark_text(mark));
}

/// The line over the diff saying which report the marks come from, or, conspicuously, why
/// they say nothing. With `ci`, CI may have a report of the commit shown.
pub(super) fn banner(ui: &mut Ui, overlay: &Overlay, on: bool, ci: bool, acts: &mut Vec<Action>) {
    if !on {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let (text, tip, warn) = match &overlay.gutter {
        // Read again: the line keeps its place, saying so, until the answer.
        Some(Ok(Some(_))) if overlay.pending => (
            crate::i18n::text("diff-coverage-checking").to_owned(),
            crate::i18n::text("diff-coverage-checking-tip").to_owned(),
            false,
        ),
        Some(Ok(Some(g))) => banner_text(g),
        Some(Err(e)) => (
            crate::i18n::text("diff-coverage-error").to_owned(),
            e.clone(),
            true,
        ),
        Some(Ok(None)) if ci => (
            crate::i18n::text("diff-coverage-none").to_owned(),
            crate::i18n::text("diff-coverage-setting-tip").to_owned(),
            false,
        ),
        // Not read yet, or no report: nothing to say.
        _ => return,
    };
    egui::Frame::new()
        .fill(if warn {
            t.warning.gamma_multiply(0.14)
        } else {
            t.chrome
        })
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let color = if warn { t.warning } else { t.text_dim };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).color(color).small())
                    .on_hover_text(tip);
                if ci {
                    import::offer(ui, overlay, acts);
                }
            });
        });
}

/// What the banner says of `g` and its tip; `true` when the marks aren't applied.
fn banner_text(g: &Gutter) -> (String, String, bool) {
    let short = |s: &str| s.chars().take(8).collect::<String>();
    let args = |id: &str, sha: &str| {
        crate::i18n::message(
            id,
            &[
                ("report", g.report.clone().into()),
                ("sha", short(sha).into()),
            ],
        )
    };
    let (id, sha) = match &g.trust {
        Trust::Current => {
            return (
                args("diff-coverage-current", &g.sha),
                crate::i18n::text("diff-coverage-legend").to_owned(),
                false,
            );
        }
        Trust::StagedTree(tree) => {
            return (
                args("diff-coverage-current-staged", tree),
                crate::i18n::text("diff-coverage-legend").to_owned(),
                false,
            );
        }
        Trust::Restaged(tree) => {
            let id = "diff-coverage-stale-restaged";
            return (args(id, tree), args("diff-coverage-staged-tip", tree), true);
        }
        Trust::StagedOnly(tree) => {
            let id = "diff-coverage-staged-only";
            return (args(id, tree), args("diff-coverage-staged-tip", tree), true);
        }
        Trust::Other(recorded) => ("diff-coverage-stale-other", recorded.as_str()),
        Trust::EditedAfter => ("diff-coverage-stale-edited", g.sha.as_str()),
        Trust::Undetermined => ("diff-coverage-undetermined", g.sha.as_str()),
        Trust::IndexDiffers => ("diff-coverage-stale-index", g.sha.as_str()),
        Trust::NoRevision => ("diff-coverage-no-revision", g.sha.as_str()),
        Trust::MergeRun => ("diff-coverage-merge-run", g.sha.as_str()),
    };
    let tip = if g.ci {
        "diff-coverage-ci-tip"
    } else {
        "diff-coverage-stale-tip"
    };
    (args(id, sha), args(tip, &g.sha), true)
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;
