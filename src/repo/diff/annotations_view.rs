//! How the analyzers' annotations (`annotations.rs`) show: a triangle beside a line, and over
//! the diff what may run, what ran, and what it said that has no line here.

use egui::{Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::annotations::{AnnotationsAct, Note, Overlay, Progress, Shown, Status, Why};
use crate::analysis::external::config::File;
use crate::analysis::external::request::Comparison;
use crate::analysis::external::{Annotation, HeadKind, Report, Revisions, Severity, Side};
use crate::i18n::{message, text as t};
use crate::repo::Action;
use crate::repo::diff::DiffAct;
use crate::repo::file_view::FileViewAct;
use crate::theme::Tokens;

const ROW_H: f32 = 18.0;

fn act(act: AnnotationsAct) -> Action {
    Action::Diff(DiffAct::Annotations(act))
}

fn color(tokens: &Tokens, severity: Severity) -> Color32 {
    match severity {
        Severity::Error => tokens.danger,
        Severity::Warning => tokens.warning,
        Severity::Info => tokens.accent,
    }
}

fn severity(severity: Severity) -> &'static str {
    t(match severity {
        Severity::Error => "diff-annotations-error",
        Severity::Warning => "diff-annotations-warning",
        Severity::Info => "diff-annotations-info",
    })
}

/// An annotation's details, on hover.
fn note_text(analyzer: &str, a: &Annotation) -> String {
    let mut out = format!("{analyzer} · {}", severity(a.severity));
    for more in [&a.rule, &a.link].into_iter().flatten() {
        out.push_str(" · ");
        out.push_str(more);
    }
    out.push('\n');
    out.push_str(&a.message);
    out
}

/// What a line's mark says: its accessible name.
pub(super) fn mark_text(worst: Severity, count: usize) -> String {
    message(
        "diff-annotations-mark",
        &[
            ("count", count.into()),
            ("severity", severity(worst).into()),
        ],
    )
}

/// What `notes` say, on hover.
pub(super) fn said(ui: &mut Ui, (shown, notes): (&Shown, &[Note])) {
    for (name, a) in notes.iter().filter_map(|&n| shown.note(n)) {
        ui.label(note_text(name, a));
    }
}

/// Paints the mark of `notes` (most severe first) just before the `+`/`−` of the line `rect`,
/// whose numbers end at `left`: a triangle in the colour of the most severe.
pub(super) fn paint_mark(
    ui: &mut Ui,
    rect: Rect,
    left: f32,
    (shown, notes): (&Shown, &[Note]),
    i: usize,
) {
    let Some((_, first)) = notes.first().and_then(|&n| shown.note(n)) else {
        return;
    };
    let worst = first.severity;
    let color = color(&Tokens::get(ui.ctx()), worst);
    let (x, y) = (left + 1.5, rect.center().y);
    let triangle = vec![pos2(x, y - 4.0), pos2(x + 6.0, y), pos2(x, y + 4.0)];
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    painter.add(egui::Shape::convex_polygon(triangle, color, Stroke::NONE));
    let hit = Rect::from_min_size(pos2(x - 1.0, rect.top()), vec2(9.0, rect.height()));
    let resp = ui
        .interact(hit, ui.id().with(("diff_annotations", i)), Sense::hover())
        .on_hover_ui(|ui| said(ui, (shown, notes)));
    let name = mark_text(worst, notes.len());
    crate::a11y::a11y(&resp, egui::WidgetType::Label, || name.clone());
}

/// What the analyzers are asked about, as the messages take it: which kind, and its commits.
pub(super) fn compared(shown: &Shown) -> [(&'static str, crate::i18n::Value<'static>); 2] {
    // A branch's name stays whole.
    let id = |rev: &str| rev.len() >= 40 && rev.bytes().all(|b| b.is_ascii_hexdigit());
    let short = |rev: &str| rev[..if id(rev) { 8 } else { rev.len() }].to_owned();
    let (kind, commits) = match (&shown.uncommitted, &shown.revisions) {
        (Some(Comparison::Staged), _) => ("staged", String::new()),
        (Some(Comparison::Since(from)), _) => ("since", short(from)),
        (Some(_), _) => ("unstaged", String::new()),
        (None, Some(Revisions { base, head, .. })) => (
            "commits",
            match base {
                Some(base) => format!("{}..{}", short(base), short(head)),
                None => short(head),
            },
        ),
        (None, None) => ("commits", String::new()),
    };
    [("kind", kind.into()), ("revisions", commits.into())]
}

/// The line over the diff about the analyzers, and what unfolds under it; nothing while they
/// are off, or when the repository brings none.
pub(super) fn banner(ui: &mut Ui, overlay: &Overlay, on: bool, acts: &mut Vec<Action>) {
    let Some(status) = overlay.status().filter(|_| on) else {
        return;
    };
    let tokens = Tokens::get(ui.ctx());
    let warn = matches!(status, Status::Failed(_) | Status::Untrusted(_));
    if *status == Status::NoAnalyzers {
        return;
    }
    egui::Frame::new()
        .fill(if warn {
            tokens.warning.gamma_multiply(0.14)
        } else {
            tokens.chrome
        })
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match status {
                Status::NoAnalyzers => {}
                Status::Unsupported => {
                    let said = t("diff-annotations-unsupported");
                    ui.label(RichText::new(said).small().color(tokens.text_dim));
                }
                Status::Failed(why) => {
                    ui.label(RichText::new(why).small().color(tokens.warning));
                }
                Status::Untrusted(file) => review(ui, &tokens, file, acts),
                Status::Shown(shown) => results(ui, &tokens, shown, acts),
            }
        });
}

/// What the analyzers' file would run, to be read before it is trusted.
fn review(ui: &mut Ui, tokens: &Tokens, file: &File, acts: &mut Vec<Action>) {
    let analyzers = file.analyzers.as_deref().unwrap_or_default();
    let said = message(
        "diff-annotations-untrusted",
        &[("count", analyzers.len().into())],
    );
    ui.label(RichText::new(said).small().color(tokens.warning));
    egui::CollapsingHeader::new(RichText::new(t("diff-annotations-review")).small())
        .id_salt("diff-annotations-review")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("diff-annotations-review-text")
                .max_height(180.0)
                .show(ui, |ui| {
                    for a in analyzers {
                        ui.label(RichText::new(&a.name).small().strong());
                        ui.label(RichText::new(&a.command).small().monospace());
                    }
                });
            ui.label(
                RichText::new(t("diff-annotations-trust-scope"))
                    .small()
                    .color(tokens.text_dim),
            );
            if ui.small_button(t("diff-annotations-trust")).clicked() {
                acts.push(act(AnnotationsAct::Trust(file.digest.clone())));
            }
        });
}

/// What a report says in one line: how much it found, which may be nothing.
fn found(report: &Report) -> String {
    let count = report.annotations.len();
    let found = message("diff-annotations-found", &[("count", count.into())]);
    match &report.tool {
        Some(tool) => format!("{found} · {tool}"),
        None => found,
    }
}

fn results(ui: &mut Ui, tokens: &Tokens, shown: &Shown, acts: &mut Vec<Action>) {
    let [kind, of] = compared(shown);
    ui.horizontal_wrapped(|ui| {
        let small = |s: String| RichText::new(s).small().color(tokens.text_dim);
        if shown.active() {
            let done = shown
                .analyzers
                .iter()
                .filter(|(_, p)| !matches!(p, Progress::Waiting | Progress::Running))
                .count();
            ui.add(crate::spinner::Spinner::new().size(10.0));
            ui.label(small(message(
                "diff-annotations-running",
                &[
                    kind,
                    of,
                    ("done", done.into()),
                    ("count", shown.analyzers.len().into()),
                ],
            )));
            if ui.small_button(t("diff-annotations-cancel")).clicked() {
                acts.push(act(AnnotationsAct::Cancel));
            }
            return;
        }
        if shown.checking && shown.unchecked.is_none() {
            ui.add(crate::spinner::Spinner::new().size(10.0));
            ui.label(small(t("diff-annotations-checking").to_owned()));
            return;
        }
        let (said, run) = if let Some(why) = &shown.unchecked {
            (
                message("diff-annotations-unchecked", &[("why", why.clone().into())]),
                "diff-annotations-run-again",
            )
        } else if shown.stale {
            (
                message("diff-annotations-stale", &[kind, of]),
                "diff-annotations-run-again",
            )
        } else if shown.ran() {
            let args = [kind, of, ("marked", shown.marked().into())];
            (
                message("diff-annotations-current", &args),
                "diff-annotations-run-again",
            )
        } else {
            (
                message("diff-annotations-not-run", &[kind, of]),
                "diff-annotations-run",
            )
        };
        ui.label(small(said));
        let names: Vec<&str> = shown.analyzers.iter().map(|(n, _)| n.as_str()).collect();
        let button = ui.small_button(t(run)).on_hover_text(names.join(", "));
        if button.clicked() {
            acts.push(act(AnnotationsAct::Run));
        }
        let distrust = ui
            .small_button(t("diff-annotations-distrust"))
            .on_hover_text(t("diff-annotations-distrust-tip"));
        if distrust.clicked() {
            acts.push(act(AnnotationsAct::Distrust));
        }
    });
    if shown.stale || shown.checking {
        return;
    }
    // No report is said outright: it must not read as nothing found.
    for (name, progress) in &shown.analyzers {
        if let Progress::Failed(failure) = progress {
            // In one line, so that it leaves the diff its room. The summaries have it all.
            let all = format!("{name}: {}", failure.text());
            let said = RichText::new(all.lines().next().unwrap_or_default());
            let line = egui::Label::new(said.small().color(tokens.warning)).truncate();
            ui.add(line).on_hover_text(all.as_str());
        }
    }
    if shown.ran() {
        summaries(ui, tokens, shown);
        listed(ui, tokens, shown, acts);
    }
}

/// What each analyzer says of the whole comparison.
fn summaries(ui: &mut Ui, tokens: &Tokens, shown: &Shown) {
    egui::CollapsingHeader::new(RichText::new(t("diff-annotations-summaries")).small())
        .id_salt("diff-annotations-summaries")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("diff-annotations-summaries-text")
                .max_height(180.0)
                .show(ui, |ui| {
                    for (name, progress) in &shown.analyzers {
                        let report = match progress {
                            Progress::Done(report) => report,
                            Progress::Failed(failure) => {
                                ui.label(RichText::new(name).small().strong());
                                let text = RichText::new(failure.text()).small();
                                ui.label(text.color(tokens.warning));
                                continue;
                            }
                            _ => continue,
                        };
                        let head = format!("{name}: {}", found(report));
                        ui.label(RichText::new(head).small().strong());
                        for summary in &report.summaries {
                            ui.label(RichText::new(&summary.title).small());
                            if !summary.text.is_empty() {
                                let text = RichText::new(&summary.text).small();
                                ui.label(text.color(tokens.text_dim));
                            }
                        }
                    }
                });
        });
}

/// One annotation without a mark, as its row says it.
pub(super) fn row_text(analyzer: &str, a: &Annotation, why: Why) -> String {
    message(
        "diff-annotations-row",
        &[
            ("analyzer", analyzer.to_owned().into()),
            ("severity", severity(a.severity).into()),
            ("place", a.place().into()),
            ("message", a.message.replace('\n', " ").into()),
            (
                "why",
                t(match why {
                    Why::NotShown => "diff-annotations-why-not-shown",
                    Why::Converted => "diff-annotations-why-converted",
                    Why::OtherFile => "diff-annotations-why-other-file",
                })
                .into(),
            ),
        ],
    )
}

/// The annotations without a mark, folded under their count; a click opens one's file at its
/// line, as the revision it is of has it.
fn listed(ui: &mut Ui, tokens: &Tokens, shown: &Shown, acts: &mut Vec<Action>) {
    if shown.listed.is_empty() {
        return;
    }
    let title = message(
        "diff-annotations-listed",
        &[("count", shown.listed.len().into())],
    );
    egui::CollapsingHeader::new(RichText::new(title).small())
        .id_salt("diff-annotations-listed")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("diff-annotations-listed-rows")
                .max_height(140.0)
                .show_rows(ui, ROW_H, shown.listed.len(), |ui, rows| {
                    for &(note, why) in &shown.listed[rows] {
                        let Some((name, a)) = shown.note(note) else {
                            continue;
                        };
                        let text = RichText::new(row_text(name, a, why))
                            .small()
                            .color(color(tokens, a.severity));
                        let label = egui::Label::new(text).truncate().sense(Sense::click());
                        let row = ui
                            .add_sized([ui.available_width(), ROW_H], label)
                            .on_hover_text(note_text(name, a));
                        if row.clicked()
                            && let Some(open) = open(a, shown.revisions.as_ref())
                        {
                            acts.push(open);
                        }
                    }
                });
        });
}

/// Opens the file of `a` at its line, at the revision of its side.
pub(super) fn open(a: &Annotation, revisions: Option<&Revisions>) -> Option<Action> {
    let revisions = revisions?;
    let rev = match a.side {
        Side::New if revisions.kind == HeadKind::WorkingTree => None,
        Side::New => Some(revisions.head.clone()),
        Side::Old => Some(revisions.base.clone()?),
    };
    Some(Action::FileView(FileViewAct::BlameAt {
        path: a.path.clone(),
        rev,
        line: usize::try_from(a.line).unwrap_or(1).max(1),
    }))
}
