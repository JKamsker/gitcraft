//! The toolbar's quality-gate chip and its popup: details, refresh, dashboard, new-code
//! results (`new_code.rs`) and binding.

use egui::{Color32, RichText, Ui};

use super::binding::Binding;
use super::new_code::ago;
use super::read::Answer;
use super::{Badge, RepoTab};
use crate::analysis::cache::Saved;
use crate::analysis::gate::{ServerGate, Stale, Unavailable, Verdict};
use crate::analysis::{Failure, Target};
use crate::repo::Action;
use crate::theme::Tokens;

fn t(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

fn word(badge: &Badge) -> &'static str {
    t(match badge {
        Badge::Unbound => "analysis-gate-unbound",
        Badge::NoConnection | Badge::NoTarget | Badge::Failed(_) => "analysis-gate-unavailable",
        Badge::Checking => "analysis-gate-checking",
        Badge::Verdict(Verdict::Passed) => "analysis-gate-passed",
        Badge::Verdict(Verdict::Failed) => "analysis-gate-failed",
        Badge::Verdict(Verdict::Pending) => "analysis-gate-pending",
        Badge::Verdict(Verdict::Unavailable(_)) => "analysis-gate-unavailable",
        Badge::Verdict(Verdict::Stale(..)) => "analysis-gate-stale",
    })
}

fn color(tokens: &Tokens, badge: &Badge) -> Color32 {
    match badge {
        Badge::Verdict(Verdict::Passed) => tokens.success,
        Badge::Verdict(Verdict::Failed) => tokens.danger,
        Badge::Verdict(Verdict::Pending | Verdict::Stale(..)) => tokens.warning,
        _ => tokens.text_faint,
    }
}

/// The sentence explaining a badge that is not a plain pass or fail.
fn detail(badge: &Badge) -> Option<String> {
    let id = match badge {
        Badge::Unbound => "analysis-gate-detail-unbound",
        Badge::NoConnection => "analysis-gate-detail-no-connection",
        Badge::NoTarget => "analysis-gate-detail-no-target",
        Badge::Checking => return None,
        Badge::Failed(failure) => return Some(failure.text()),
        Badge::Verdict(Verdict::Passed | Verdict::Failed) => return None,
        Badge::Verdict(Verdict::Pending) => "analysis-gate-detail-pending",
        Badge::Verdict(Verdict::Unavailable(Unavailable::NotAnalyzed)) => {
            "analysis-gate-detail-not-analyzed"
        }
        Badge::Verdict(Verdict::Unavailable(Unavailable::NoGate)) => "analysis-gate-detail-no-gate",
        Badge::Verdict(Verdict::Unavailable(Unavailable::Unrecognized)) => {
            "analysis-gate-detail-unrecognized"
        }
        Badge::Verdict(Verdict::Stale(stale, gate)) => return Some(stale_text(stale, *gate)),
    };
    Some(t(id).to_owned())
}

fn stale_text(stale: &Stale, gate: ServerGate) -> String {
    let reason = match stale {
        Stale::RevisionUnknown => t("analysis-stale-revision-unknown").to_owned(),
        Stale::HeadUnknown => t("analysis-stale-head-unknown").to_owned(),
        Stale::TaskFailed => t("analysis-stale-task-failed").to_owned(),
        Stale::Mismatch { analyzed, open } => crate::i18n::message(
            "analysis-stale-mismatch",
            &[
                ("analyzed", super::super::short(analyzed).to_owned().into()),
                ("open", super::super::short(open).to_owned().into()),
            ],
        ),
    };
    let reported = reported(gate);
    crate::i18n::message(
        "analysis-stale-reported",
        &[("reason", reason.into()), ("reported", reported.into())],
    )
}

/// `2016-12-12T17:12:45+0100` → the localized date, the time and the server's offset.
fn when(raw: &str) -> String {
    match (raw.get(..10), raw.get(11..16), raw.get(19..)) {
        (Some(day), Some(time), Some(offset)) => {
            format!("{} {time} {offset}", crate::i18n::date_iso(day))
        }
        _ => raw.to_owned(),
    }
}

/// What the user asked for in the popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Nothing,
    Refresh,
    Cancel,
}

/// The gate as the server reported it, regardless of the open commit.
fn reported(gate: ServerGate) -> &'static str {
    t(match gate {
        ServerGate::Ok => "analysis-gate-passed",
        ServerGate::Error | ServerGate::Warn => "analysis-gate-failed",
        ServerGate::None | ServerGate::Unknown => "analysis-gate-unavailable",
    })
}

/// The last result read, with when and of which commit: context only, never a verdict.
fn last_known(saved: &Saved) -> String {
    let revision = saved
        .observation
        .analysis
        .as_ref()
        .and_then(|a| a.revision.as_deref());
    crate::i18n::message(
        "analysis-gate-last-known",
        &[
            ("when", ago(saved.read).into()),
            ("reported", reported(saved.observation.gate).into()),
            ("commit", commit(revision).into()),
        ],
    )
}

/// The analyzed commit in short, or that it is unknown.
fn commit(revision: Option<&str>) -> String {
    revision.map_or_else(
        || t("analysis-gate-revision-unknown").to_owned(),
        |r| super::super::short(r).to_owned(),
    )
}

impl RepoTab {
    /// The chip after the branch in the toolbar; hidden without any Sonar configuration.
    pub(in crate::repo) fn quality_gate_chip(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        self.poll_quality_gate(ui.ctx(), false);
        let Some(badge) = self.quality_gate_badge(ui.ctx()) else {
            return;
        };
        let tokens = Tokens::get(ui.ctx());
        let label = RichText::new(crate::i18n::message(
            "analysis-gate-chip",
            &[("state", word(&badge).into())],
        ))
        .small()
        .color(color(&tokens, &badge));
        let button = ui
            .add(egui::Button::new(label).frame(false))
            .on_hover_text(detail(&badge).unwrap_or_else(|| word(&badge).to_owned()));
        let mut asked = Asked::Nothing;
        egui::Popup::menu(&button)
            .width(420.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                asked = self.gate_details(ui, &badge, acts);
                ui.separator();
                self.binding_editor(ui);
            });
        match asked {
            Asked::Nothing => {}
            Asked::Refresh => self.poll_quality_gate(ui.ctx(), true),
            Asked::Cancel => self.cancel_quality_gate(ui.ctx()),
        }
    }

    fn gate_details(&self, ui: &mut Ui, badge: &Badge, acts: &mut Vec<Action>) -> Asked {
        ui.strong(word(badge));
        if let Some(text) = detail(badge) {
            ui.label(text);
        }
        let wanted = self.gate_context(ui.ctx()).ok();
        let answer = wanted
            .as_ref()
            .and_then(|(_, q, c)| self.quality_gate.current(q, c));
        if let Some(answer) = answer {
            self.answer_details(ui, answer);
        }
        // Without a current answer (not read yet, or the read failed), what the server last said.
        if matches!(badge, Badge::Checking | Badge::Failed(_))
            && let Some((_, q, c)) = &wanted
            && let Some(saved) = self.quality_gate.known(q, c)
        {
            ui.label(RichText::new(last_known(saved)).small());
        }
        let mut asked = Asked::Nothing;
        ui.horizontal(|ui| {
            if let Some(Answer { result: Ok(o), .. }) = answer
                && ui.button(t("analysis-gate-open-dashboard")).clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&o.dashboard));
            }
            if !matches!(
                badge,
                Badge::Checking | Badge::Failed(_) | Badge::Verdict(_)
            ) {
                return;
            }
            // Refresh keeps its place while a read runs, so that a double click doesn't cancel.
            let reading = self.quality_gate.reading();
            let refused = if matches!(badge, Badge::Failed(Failure::BindingMismatch)) {
                Some(Failure::BindingMismatch)
            } else {
                crate::network::refused().map(|_| Failure::Offline)
            };
            let refresh = egui::Button::new(t("analysis-gate-refresh"));
            let mut refresh = ui.add_enabled(!reading && refused.is_none(), refresh);
            if let Some(refused) = refused {
                refresh = refresh.on_disabled_hover_text(refused.text());
            }
            if refresh.clicked() {
                asked = Asked::Refresh;
            }
            if reading {
                if ui.button(t("analysis-gate-cancel")).clicked() {
                    asked = Asked::Cancel;
                }
                ui.label(RichText::new(t("analysis-gate-reading")).small());
            }
        });
        self.new_code_details(ui, badge, answer, acts);
        asked
    }

    fn answer_details(&self, ui: &mut Ui, answer: &Answer) {
        let target = match &answer.query.target {
            Target::Branch(name) => crate::i18n::message(
                "analysis-gate-target-branch",
                &[("name", name.clone().into())],
            ),
            Target::PullRequest(key) => {
                crate::i18n::message("analysis-gate-target-pr", &[("key", key.clone().into())])
            }
        };
        let faint = Tokens::get(ui.ctx()).text_faint;
        let line = |ui: &mut Ui, text: String| {
            ui.label(RichText::new(text).small().color(faint));
        };
        line(
            ui,
            crate::i18n::message(
                "analysis-gate-project",
                &[
                    ("project", answer.query.project.clone().into()),
                    ("target", target.into()),
                ],
            ),
        );
        if let Ok(observation) = &answer.result
            && let Some(analysis) = &observation.analysis
        {
            let date = analysis.date.as_deref().map(when).unwrap_or_default();
            let revision = commit(analysis.revision.as_deref());
            line(
                ui,
                crate::i18n::message(
                    "analysis-gate-analysis",
                    &[("date", date.into()), ("revision", revision.into())],
                ),
            );
            for metric in observation.failing.iter().take(10) {
                line(ui, format!("• {metric}"));
            }
        }
        line(
            ui,
            crate::i18n::message(
                "analysis-gate-open-commit",
                &[(
                    "commit",
                    super::super::short(&self.refs.head).to_owned().into(),
                )],
            ),
        );
        if answer.result.is_ok() {
            line(
                ui,
                crate::i18n::message(
                    "analysis-gate-refreshed",
                    &[("minutes", (answer.at.elapsed().as_secs() / 60).into())],
                ),
            );
        }
    }

    /// Edits the repository's binding; saved only when valid.
    fn binding_editor(&mut self, ui: &mut Ui) {
        let account = crate::connections::current().choices.sonar;
        if !account.configured() {
            ui.label(t("analysis-gate-detail-no-connection"));
        }
        let id = egui::Id::new(("sonar-binding-editor", &self.path));
        let saved = Binding::load(ui.ctx(), &self.path);
        let mut draft = ui
            .ctx()
            .data(|d| d.get_temp::<Binding>(id))
            .or_else(|| saved.clone())
            .unwrap_or_default();
        ui.label(t("analysis-binding-title"));
        ui.horizontal(|ui| {
            ui.label(t("analysis-binding-project"));
            ui.text_edit_singleline(&mut draft.project);
        });
        ui.horizontal(|ui| {
            ui.label(t("analysis-binding-branches"));
            ui.add(egui::TextEdit::singleline(&mut draft.branches).hint_text("master=main"));
        });
        ui.checkbox(
            &mut draft.pull_requests,
            t("analysis-binding-pull-requests"),
        );
        let valid = draft.validate();
        if let Err(message) = valid {
            ui.label(RichText::new(t(message)).small());
        }
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    valid.is_ok() && account.configured(),
                    egui::Button::new(t("analysis-binding-save")),
                )
                .clicked()
            {
                draft.connection = account.identity();
                draft.project = draft.project.trim().to_owned();
                Binding::store(ui.ctx(), &self.path, Some(&draft));
                match saved.clone() {
                    Some(old)
                        if (&old.project, &old.connection)
                            != (&draft.project, &draft.connection) =>
                    {
                        self.forget_quality_gate(ui.ctx(), old);
                    }
                    _ => self.quality_gate.schedule = super::schedule::Schedule::default(),
                }
                keep = false;
            }
            if let Some(old) = &saved
                && ui.button(t("analysis-binding-remove")).clicked()
            {
                Binding::store(ui.ctx(), &self.path, None);
                self.forget_quality_gate(ui.ctx(), old.clone());
                keep = false;
            }
        });
        ui.ctx().data_mut(|d| {
            if keep {
                d.insert_temp(id, draft);
            } else {
                d.remove::<Binding>(id);
            }
        });
    }
}
