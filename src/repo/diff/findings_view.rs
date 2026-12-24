//! How the findings gutter (`findings.rs`) shows: a severity mark beside a changed line, the
//! line over the diff saying whose findings these are (or, conspicuously, why none is shown),
//! and the list of the file's findings without a mark.

use egui::{Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::findings::{Gutter, Overlay, Stale, Status, Why, open_at};
use crate::analysis::findings::{Finding, Severity};
use crate::analysis::positions::{Reason, normalize};
use crate::repo::Action;
use crate::theme::Tokens;

fn t(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

fn short(sha: &str) -> String {
    sha.chars().take(8).collect()
}

/// The colour of a severity: red for blocker and high, orange for medium, grey below.
pub(super) fn severity_color(tokens: &Tokens, severity: Option<Severity>) -> Color32 {
    match severity {
        Some(Severity::Blocker | Severity::High) => tokens.danger,
        Some(Severity::Medium) => tokens.warning,
        _ => tokens.text_faint,
    }
}

fn qualities(finding: &Finding) -> String {
    let names: Vec<&str> = finding.qualities().map(|q| q.label()).collect();
    names.join(", ")
}

/// A finding's details: severity and type, message, rule and link.
pub(super) fn note_text(finding: &Finding) -> String {
    crate::i18n::message(
        "diff-findings-note",
        &[
            ("severity", Severity::label(finding.severity).into()),
            ("quality", qualities(finding).into()),
            ("message", finding.message.clone().into()),
            ("rule", finding.rule.clone().into()),
            ("link", finding.link.clone().into()),
        ],
    )
}

/// What a line's mark says, in words: its accessible name.
pub(super) fn mark_text(gutter: &Gutter, found: &[usize]) -> String {
    let worst = found
        .first()
        .and_then(|&i| gutter.findings.get(i))
        .and_then(|f| f.severity);
    crate::i18n::message(
        "diff-findings-mark",
        &[
            ("count", found.len().into()),
            ("severity", Severity::label(worst).into()),
        ],
    )
}

/// Paints the mark of the findings `found` (most severe first) between the `+`/`−` column
/// and the text of the line `rect`, whose gutter ends at `left`: a diamond in the colour of
/// the most severe. Hovering lists them all; a click opens the most severe in SonarQube.
pub(super) fn paint_mark(
    ui: &mut Ui,
    rect: Rect,
    left: f32,
    (gutter, found): (&Gutter, &[usize]),
    i: usize,
) {
    let tokens = Tokens::get(ui.ctx());
    let first = found.first().and_then(|&f| gutter.findings.get(f));
    let color = severity_color(&tokens, first.and_then(|f| f.severity));
    let center = pos2(left + 19.5, rect.center().y);
    let r = 3.5;
    let diamond = vec![
        pos2(center.x, center.y - r),
        pos2(center.x + r, center.y),
        pos2(center.x, center.y + r),
        pos2(center.x - r, center.y),
    ];
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    painter.add(egui::Shape::convex_polygon(diamond, color, Stroke::NONE));
    let hit = Rect::from_center_size(center, vec2(2.0 * r + 4.0, rect.height()));
    let resp = ui
        .interact(hit, ui.id().with(("diff_findings", i)), Sense::click())
        .on_hover_ui(|ui| {
            for &f in found {
                if let Some(finding) = gutter.findings.get(f) {
                    ui.label(note_text(finding));
                }
            }
            ui.weak(t("diff-findings-mark-tip"));
        });
    crate::a11y::a11y(&resp, egui::WidgetType::Button, || mark_text(gutter, found));
    if resp.clicked()
        && let Some(finding) = first
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(&finding.link));
    }
}

/// Why a finding of the file has no mark, in words.
pub(super) fn why_text(why: Why) -> &'static str {
    t(match why {
        Why::WholeFile => "diff-findings-why-whole-file",
        Why::Hidden => "diff-findings-why-hidden",
        Why::Unplaced(reason) => match reason {
            Reason::ProjectLevel => "diff-findings-why-project",
            Reason::NotInDiff => "diff-findings-why-not-in-diff",
            Reason::FileDeleted => "diff-findings-why-deleted",
            Reason::Binary => "diff-findings-why-binary",
            Reason::OutsideChanges => "diff-findings-why-outside",
            Reason::RevisionUnknown | Reason::RevisionMismatch => "diff-findings-why-revision",
        },
    })
}

/// What the line over the diff says of `status`, its tip, and whether it warns.
pub(super) fn banner_text(
    status: &Result<Status, String>,
    pending: bool,
) -> Option<(String, String, bool)> {
    let stale = |text: String| Some((text, t("diff-findings-stale-tip").to_owned(), true));
    match status {
        Err(e) => Some((t("diff-findings-error").to_owned(), e.clone(), true)),
        Ok(Status::Shown(_)) if pending => Some((
            t("diff-findings-checking-again").to_owned(),
            t("diff-findings-legend").to_owned(),
            false,
        )),
        Ok(Status::Shown(g)) => {
            let sha = ("sha", short(&g.analyzed).into());
            let text = if g.findings.is_empty() {
                crate::i18n::message("diff-findings-none", &[sha])
            } else {
                crate::i18n::message(
                    "diff-findings-current",
                    &[sha, ("marked", g.marked().into())],
                )
            };
            Some((text, t("diff-findings-legend").to_owned(), false))
        }
        Ok(Status::Unavailable) => Some((
            t("diff-findings-unavailable").to_owned(),
            t("diff-findings-setting-tip").to_owned(),
            false,
        )),
        Ok(Status::Checking) => Some((
            t("diff-findings-checking").to_owned(),
            t("diff-findings-setting-tip").to_owned(),
            false,
        )),
        Ok(Status::Failed(reason)) => Some((
            crate::i18n::message("diff-findings-failed", &[("reason", reason.clone().into())]),
            reason.clone(),
            true,
        )),
        Ok(Status::Stale(Stale::Gate)) => stale(t("diff-findings-stale-gate").to_owned()),
        Ok(Status::Stale(Stale::Changed)) => stale(t("diff-findings-stale-changed").to_owned()),
        Ok(Status::Stale(Stale::NoCommit)) => stale(t("diff-findings-stale-commit").to_owned()),
        Ok(Status::Stale(Stale::OtherCommit(sha))) => stale(crate::i18n::message(
            "diff-findings-stale-other",
            &[("sha", short(sha).into())],
        )),
    }
}

/// `path:line` (the repository path, from what SonarQube reported for `project`), the path
/// alone, or the project.
fn place(finding: &Finding, project: &str) -> String {
    let path = finding.path.as_deref().map(|p| normalize(p, project));
    match (path, finding.line) {
        (Some(path), Some(line)) => format!("{path}:{line}"),
        (Some(path), None) => path,
        (None, _) => t("analysis-finding-project").to_owned(),
    }
}

/// One finding of `gutter` without a mark, as its row says it.
pub(super) fn row_text(gutter: &Gutter, finding: &Finding, why: Why) -> String {
    crate::i18n::message(
        "diff-findings-row",
        &[
            ("severity", Severity::label(finding.severity).into()),
            ("place", place(finding, &gutter.project).into()),
            ("message", finding.message.clone().into()),
            ("why", why_text(why).into()),
        ],
    )
}

/// The line over the diff saying whose findings the marks are, or why there are none, and
/// under it the file's findings without a mark; nothing while the marks are off.
pub(super) fn banner(ui: &mut Ui, overlay: &Overlay, on: bool, acts: &mut Vec<Action>) {
    let Some(status) = overlay.status().filter(|_| on) else {
        return;
    };
    let Some((text, tip, warn)) = banner_text(status, overlay.pending()) else {
        return;
    };
    let tokens = Tokens::get(ui.ctx());
    egui::Frame::new()
        .fill(if warn {
            tokens.warning.gamma_multiply(0.14)
        } else {
            tokens.chrome
        })
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let color = if warn {
                tokens.warning
            } else {
                tokens.text_dim
            };
            ui.label(RichText::new(text).color(color).small())
                .on_hover_text(tip);
            if let Ok(Status::Shown(gutter)) = status
                && !overlay.pending()
            {
                listed(ui, &tokens, gutter, acts);
            }
        });
}

/// The file's findings without a mark, folded under a count; a click on one opens its file
/// at its line, at the analyzed commit.
fn listed(ui: &mut Ui, tokens: &Tokens, gutter: &Gutter, acts: &mut Vec<Action>) {
    if gutter.listed.is_empty() {
        return;
    }
    let title = crate::i18n::message(
        "diff-findings-listed",
        &[("count", gutter.listed.len().into())],
    );
    egui::CollapsingHeader::new(RichText::new(title).small())
        .id_salt("diff-findings-listed")
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("diff-findings-listed-rows")
                .max_height(140.0)
                .show(ui, |ui| {
                    for &(index, why) in &gutter.listed {
                        let Some(finding) = gutter.findings.get(index) else {
                            continue;
                        };
                        let text = RichText::new(row_text(gutter, finding, why))
                            .small()
                            .color(severity_color(tokens, finding.severity));
                        let row = ui
                            .add(egui::Label::new(text).truncate().sense(Sense::click()))
                            .on_hover_text(crate::i18n::message(
                                "diff-findings-row-tip",
                                &[
                                    ("details", note_text(finding).into()),
                                    ("sha", short(&gutter.analyzed).into()),
                                ],
                            ));
                        if row.clicked()
                            && let Some(open) = open_at(finding, &gutter.project, &gutter.analyzed)
                        {
                            acts.push(open);
                        }
                    }
                });
        });
}
