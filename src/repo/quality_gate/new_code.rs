//! The popup's new-code block (issue #203, slice 2): metrics and the findings list with
//! severity and software-quality filters. Results are shown only for an analysis verified to
//! be of the open commit (the rule that allows "Passed"); otherwise the block says they are
//! stale and shows none of them.

use std::sync::Arc;

use egui::{Color32, RichText, Ui};

use super::{Answer, Badge, RepoTab};
use crate::analysis::Failure;
use crate::analysis::findings::{self, Filter, Finding, Metric, Quality, Report, Severity};
use crate::analysis::gate::Verdict;
use crate::repo::Action;
use crate::repo::diff::findings::open_at;
use crate::theme::Tokens;

/// The list's height; longer lists scroll.
const LIST_HEIGHT: f32 = 220.0;

fn t(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

/// What the block shows for the badge and the answer behind it.
#[derive(Debug, PartialEq)]
pub(super) enum Shown<'a> {
    /// Nothing to say: no verdict, no analysis, pending, or not read (yet).
    Nothing,
    /// The analysis is not of the open commit: results are hidden.
    Stale,
    /// Another analysis landed while the results were read: hidden until read again.
    Changed,
    Failed(&'a Failure),
    Verified(&'a Arc<Report>),
}

pub(super) fn shown<'a>(badge: &Badge, answer: Option<&'a Answer>) -> Shown<'a> {
    let Badge::Verdict(verdict) = badge else {
        return Shown::Nothing;
    };
    let report = answer.and_then(|a| a.report.as_ref());
    match (verdict, report) {
        (Verdict::Stale(..), _) => Shown::Stale,
        (Verdict::Passed | Verdict::Failed, Some(Ok(report))) => {
            if findings::verified(verdict, report) {
                Shown::Verified(report)
            } else {
                Shown::Changed
            }
        }
        (Verdict::Passed | Verdict::Failed, Some(Err(failure))) => Shown::Failed(failure),
        _ => Shown::Nothing,
    }
}

fn metric_label(metric: Metric) -> &'static str {
    t(match metric {
        Metric::NewReliability => "analysis-metric-new-reliability",
        Metric::NewSecurity => "analysis-metric-new-security",
        Metric::NewMaintainability => "analysis-metric-new-maintainability",
        Metric::NewHotspots => "analysis-metric-new-hotspots",
        Metric::NewCoverage => "analysis-metric-new-coverage",
        Metric::NewDuplications => "analysis-metric-new-duplications",
        Metric::NewLines => "analysis-metric-new-lines",
        Metric::Coverage => "analysis-metric-coverage",
        Metric::Duplications => "analysis-metric-duplications",
    })
}

fn metric_value(metric: Metric, value: Option<f64>) -> String {
    let id = match value {
        None => return t("analysis-metric-missing").to_owned(),
        Some(_) if metric.percent() => "analysis-metric-percent",
        Some(_) => "analysis-metric-count",
    };
    crate::i18n::message(id, &[("value", value.unwrap_or_default().into())])
}

fn severity_label(severity: Option<Severity>) -> &'static str {
    Severity::label(severity)
}

fn quality_label(quality: Quality) -> &'static str {
    quality.label()
}

fn severity_color(tokens: &Tokens, severity: Option<Severity>) -> Color32 {
    match severity {
        Some(Severity::Blocker | Severity::High) => tokens.danger,
        Some(Severity::Medium) => tokens.warning,
        _ => tokens.text_faint,
    }
}

/// How long ago gitcraft read something, from Unix seconds.
pub(super) fn ago(read: i64) -> String {
    crate::git::relative_time(read, crate::git::now())
}

/// `path:line`, the path alone, or the project for findings without a file.
fn place(finding: &Finding) -> String {
    match (&finding.path, finding.line) {
        (Some(path), Some(line)) => format!("{path}:{line}"),
        (Some(path), None) => path.clone(),
        (None, _) => t("analysis-finding-project").to_owned(),
    }
}

fn row_text(finding: &Finding) -> String {
    let qualities: Vec<&str> = finding.qualities().map(quality_label).collect();
    crate::i18n::message(
        "analysis-finding-row",
        &[
            ("severity", severity_label(finding.severity).into()),
            ("quality", qualities.join(", ").into()),
            ("place", place(finding).into()),
            ("message", finding.message.clone().into()),
        ],
    )
}

fn hover_text(finding: &Finding) -> String {
    crate::i18n::message(
        if finding.path.is_some() {
            "analysis-finding-hover"
        } else {
            "analysis-finding-hover-project"
        },
        &[
            ("message", finding.message.clone().into()),
            ("rule", finding.rule.clone().into()),
            (
                "status",
                finding.status.clone().unwrap_or_else(|| "—".into()).into(),
            ),
            ("place", place(finding).into()),
        ],
    )
}

/// What a finding of the popup opens inside gitcraft: its file at the analyzed commit.
#[derive(Clone, Copy)]
struct Opener<'a> {
    project: &'a str,
    revision: &'a str,
}

impl<'a> Opener<'a> {
    fn of(answer: &'a Answer) -> Self {
        let revision = answer
            .result
            .as_ref()
            .ok()
            .and_then(|o| o.analysis.as_ref())
            .and_then(|a| a.revision.as_deref())
            .unwrap_or_default();
        Self {
            project: &answer.query.project,
            revision,
        }
    }

    /// The file view of `finding`'s file at its line; `None` for a finding about the project.
    fn open(&self, finding: &Finding) -> Option<Action> {
        open_at(finding, self.project, self.revision)
    }
}

fn measures(ui: &mut Ui, report: &Report) {
    let faint = Tokens::get(ui.ctx()).text_faint;
    egui::Grid::new("sonar-new-code-measures")
        .num_columns(2)
        .show(ui, |ui| {
            for metric in Metric::ALL {
                if metric == Metric::Coverage {
                    ui.label(RichText::new(t("analysis-metric-overall")).small().strong());
                    ui.end_row();
                }
                ui.label(RichText::new(metric_label(metric)).small().color(faint));
                ui.label(RichText::new(metric_value(metric, report.measure(metric))).small());
                ui.end_row();
            }
        });
}

/// The minimum-severity and software-quality pickers; plain selectable labels, so that no
/// nested popup closes the gate's popup.
fn filters(ui: &mut Ui, filter: &mut Filter) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(t("analysis-filter-severity")).small());
        ui.selectable_value(&mut filter.severity, None, t("analysis-filter-all"));
        for severity in Severity::ALL {
            ui.selectable_value(
                &mut filter.severity,
                Some(severity),
                severity_label(Some(severity)),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(t("analysis-filter-quality")).small());
        ui.selectable_value(&mut filter.quality, None, t("analysis-filter-all"));
        for quality in Quality::ALL {
            ui.selectable_value(&mut filter.quality, Some(quality), quality_label(quality));
        }
    });
}

impl RepoTab {
    /// The block after the gate's details; nothing when there is nothing to say.
    pub(super) fn new_code_details(
        &self,
        ui: &mut Ui,
        badge: &Badge,
        answer: Option<&Answer>,
        acts: &mut Vec<Action>,
    ) {
        let shown = shown(badge, answer);
        if shown == Shown::Nothing {
            return;
        }
        ui.separator();
        ui.strong(t("analysis-new-code-title"));
        match shown {
            Shown::Nothing => {}
            Shown::Stale => {
                ui.label(t("analysis-new-code-stale"));
            }
            Shown::Changed => {
                ui.label(t("analysis-new-code-changed"));
            }
            Shown::Failed(failure) => {
                ui.label(failure.text());
            }
            Shown::Verified(report) => {
                if crate::git::now().saturating_sub(report.read) >= 60 {
                    ui.label(
                        RichText::new(crate::i18n::message(
                            "analysis-findings-read",
                            &[("when", ago(report.read).into())],
                        ))
                        .small(),
                    );
                }
                measures(ui, report);
                self.findings_list(ui, report, answer.map(Opener::of), acts);
            }
        }
    }

    fn findings_list(
        &self,
        ui: &mut Ui,
        report: &Report,
        opener: Option<Opener<'_>>,
        acts: &mut Vec<Action>,
    ) {
        ui.add_space(4.0);
        if report.total == 0 {
            ui.label(t("analysis-findings-none"));
            return;
        }
        let id = egui::Id::new(("sonar-findings-filter", &self.path));
        let mut filter = ui
            .ctx()
            .data(|d| d.get_temp::<Filter>(id))
            .unwrap_or_default();
        filters(ui, &mut filter);
        ui.ctx().data_mut(|d| d.insert_temp(id, filter));
        let matching: Vec<&Finding> = report
            .findings
            .iter()
            .filter(|f| filter.matches(f))
            .collect();
        ui.label(
            RichText::new(crate::i18n::message(
                "analysis-findings-count",
                &[
                    ("shown", matching.len().into()),
                    ("total", report.total.into()),
                ],
            ))
            .small(),
        );
        if report.findings.len() < report.total {
            ui.label(
                RichText::new(crate::i18n::message(
                    "analysis-findings-capped",
                    &[("listed", report.findings.len().into())],
                ))
                .small(),
            );
        }
        let tokens = Tokens::get(ui.ctx());
        let row_height = ui.text_style_height(&egui::TextStyle::Small);
        egui::ScrollArea::vertical()
            .id_salt(("sonar-findings", &self.path))
            .max_height(LIST_HEIGHT)
            .show_rows(ui, row_height, matching.len(), |ui, range| {
                for finding in &matching[range] {
                    let text = RichText::new(row_text(finding))
                        .small()
                        .color(severity_color(&tokens, finding.severity));
                    let row = ui
                        .add(
                            egui::Label::new(text)
                                .truncate()
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text(hover_text(finding));
                    // A right-click opens it in SonarQube: no nested menu, which would
                    // close the gate's popup.
                    if row.secondary_clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&finding.link));
                    }
                    if row.clicked() {
                        match opener.and_then(|o| o.open(finding)) {
                            Some(open) => {
                                acts.push(open);
                                ui.close();
                            }
                            // A finding about the project has no file to open here.
                            None => ui.ctx().open_url(egui::OpenUrl::new_tab(&finding.link)),
                        }
                    }
                }
            });
    }
}
