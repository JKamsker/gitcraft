//! The ledger as it is shown: what it is compared with, its patches with what was found of each,
//! and the fork's commits that aren't in it.

use egui::{RichText, Ui, WidgetType};

use super::words::{self, Said, flag_word, status_word};
use super::{Act, State, act};
use crate::a11y::a11y;
use crate::git;
use crate::i18n::{message, text};
use crate::insights::Evidence;
use crate::insights::cherry_plan::Brief;
use crate::insights::patch_ledger::{
    Applying, Change, Checked, Conflict, Entry, Flag, Report, Standing, Upstream,
};
use crate::repo::insights::{common, refs};
use crate::repo::{Action, short};
use crate::theme::{self, Tokens};

/// So many conflicting files of a patch are listed.
const SHOWN_FILES: usize = 20;

/// What is compared, and how it stands on the whole.
pub(super) fn head(ui: &mut Ui, state: &State, branches: &[String], acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let Some(loaded) = state.read.ready() else {
        return;
    };
    let ledger = &loaded.ledger;
    let report = state.report.ready();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_enabled_ui(!state.saving, |ui| {
            ui.label(RichText::new(text("patch-ledger-upstream")).size(12.0));
            let shown = match report.map(|r| &r.upstream) {
                Some(Upstream::At { name, .. }) => git::short_ref(name),
                _ => ledger
                    .upstream
                    .as_deref()
                    .map_or(text("patch-ledger-choose"), git::short_ref),
            };
            let tip = text("patch-ledger-upstream-tip");
            let chosen = ledger.upstream.as_deref();
            // What is checked out is the fork's.
            let others = branches.get(1..).unwrap_or_default();
            if let Some(name) =
                refs::picker(ui, "patch-ledger-upstream", tip, others, chosen, shown)
            {
                acts.push(act(Act::Change(Change::Upstream(Some(name)))));
            }
            ui.label(RichText::new(text("patch-ledger-branch")).size(12.0));
            let chosen = ledger.branch.as_deref().unwrap_or("HEAD");
            let shown = match chosen {
                "HEAD" => text("patch-ledger-checked-out"),
                name => git::short_ref(name),
            };
            let tip = text("patch-ledger-branch-tip");
            if let Some(name) = refs::picker(
                ui,
                "patch-ledger-branch",
                tip,
                branches,
                Some(chosen),
                shown,
            ) {
                let name = Some(name).filter(|n| n != "HEAD");
                acts.push(act(Act::Change(Change::Branch(name))));
            }
        });
        if state.report.loading {
            ui.add(crate::spinner::Spinner::new());
            ui.label(RichText::new(text("patch-ledger-checking")).color(t.text_dim));
        }
    });
    if let Some(error) = state.report.error() {
        ui.label(RichText::new(error).color(t.danger));
    }
    let Some(report) = report else {
        return;
    };
    common::provenance(ui, &report.provenance);
    compared_with(ui, &report.upstream, &t);
    if !ledger.entries.is_empty() {
        ui.label(RichText::new(summary(&ledger.entries, report)).color(t.text_dim));
        ui.label(
            RichText::new(text("patch-ledger-caveat"))
                .size(11.5)
                .color(t.text_faint),
        );
    }
}

fn compared_with(ui: &mut Ui, upstream: &Upstream, t: &Tokens) {
    let said = match upstream {
        Upstream::Unset => text("patch-ledger-no-upstream").to_owned(),
        Upstream::Gone(name) => message(
            "patch-ledger-upstream-gone",
            &[("name", git::short_ref(name).into())],
        ),
        Upstream::At {
            guessed: true,
            name,
            ..
        } => message(
            "patch-ledger-upstream-guessed",
            &[("name", git::short_ref(name).into())],
        ),
        Upstream::At { .. } => return,
    };
    ui.label(RichText::new(said).color(t.warning));
}

fn summary(entries: &[Entry], report: &Report) -> String {
    let flags: Vec<Flag> = entries
        .iter()
        .filter_map(|e| Some(found(report, e)?.flags(e.status)))
        .flatten()
        .collect();
    let count = |flag: Flag| flags.iter().filter(|f| **f == flag).count();
    message(
        "patch-ledger-summary",
        &[
            ("count", entries.len().into()),
            ("upstreamed", count(Flag::PossiblyUpstreamed).into()),
            ("conflicting", count(Flag::Conflicts).into()),
        ],
    )
}

/// What was found of `entry`: nothing yet, when it is about another commit since.
fn found<'a>(report: &'a Report, entry: &Entry) -> Option<&'a Checked> {
    let is = |c: &&Checked| c.id == entry.id && c.named == entry.commit;
    report.entries.iter().find(is)
}

/// The patches, then the commits that aren't written down.
pub(super) fn entries(ui: &mut Ui, state: &State, table: bool, acts: &mut Vec<Action>) {
    let Some(loaded) = state.read.ready() else {
        return;
    };
    let entries = &loaded.ledger.entries;
    let report = state.report.ready();
    if entries.is_empty() {
        common::unavailable(
            ui,
            text("patch-ledger-empty"),
            text("patch-ledger-empty-why"),
        );
    } else if table {
        as_table(ui, entries, report, acts);
    } else {
        for entry in entries {
            ui.push_id(entry.id, |ui| patch(ui, entry, report, acts));
        }
    }
    if let Some(report) = report {
        unrecorded(ui, &report.unrecorded, acts);
    }
}

fn commit_link(ui: &mut Ui, commit: &str, title: &str, acts: &mut Vec<Action>) {
    if ui
        .link(RichText::new(short(commit)).monospace())
        .on_hover_text(title)
        .clicked()
    {
        acts.push(Action::SelectHash(commit.to_owned()));
    }
}

fn patch(ui: &mut Ui, entry: &Entry, report: Option<&Report>, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let checked = report.and_then(|r| found(r, entry));
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        crate::repo::widgets::chip(ui, status_word(entry.status), t.text_dim);
        let flags = checked.map(|c| c.flags(entry.status)).unwrap_or_default();
        for flag in flags {
            crate::repo::widgets::chip(ui, flag_word(flag), flag_color(flag, &t));
        }
        ui.label(RichText::new(&entry.purpose).font(theme::medium(13.0)));
        let title = checked.and_then(|c| c.commit.as_ref());
        let title = title.map_or(entry.commit.as_str(), |c| &c.summary);
        commit_link(ui, &entry.commit, title, acts);
        let edit = ui.small_button(text("patch-ledger-edit"));
        let args = [("purpose", entry.purpose.as_str().into())];
        a11y(
            &edit,
            WidgetType::Button,
            message("patch-ledger-edit-name", &args),
        );
        if edit.clicked() {
            acts.push(act(Act::Edit(entry.id)));
        }
    });
    ui.indent("patch-ledger-findings", |ui| {
        written_down(ui, entry, &t, acts);
        if let (Some(report), Some(checked)) = (report, checked) {
            findings(ui, entry, checked, report, acts);
        }
    });
}

fn flag_color(flag: Flag, t: &Tokens) -> egui::Color32 {
    match flag {
        Flag::Conflicts | Flag::PossiblyReverted => t.danger,
        _ => t.warning,
    }
}

/// The link and the test, as the user wrote them.
fn written_down(ui: &mut Ui, entry: &Entry, t: &Tokens, acts: &mut Vec<Action>) {
    let link = entry.link.trim();
    if crate::pull_request::is_web_url(link) {
        if ui.link(link).clicked() {
            acts.push(Action::OpenUrl(link.to_owned()));
        }
    } else if !link.is_empty() {
        ui.label(link);
    }
    let said = if entry.test.trim().is_empty() {
        RichText::new(text("patch-ledger-no-test")).color(t.text_faint)
    } else {
        let said = message(
            "patch-ledger-guarded",
            &[("test", entry.test.trim().into())],
        );
        RichText::new(said).color(t.text_dim)
    };
    ui.label(said.size(12.0));
}

/// What was found, a line for each with how it is known.
fn findings(
    ui: &mut Ui,
    entry: &Entry,
    checked: &Checked,
    report: &Report,
    acts: &mut Vec<Action>,
) {
    let t = Tokens::get(ui.ctx());
    finding(
        ui,
        Evidence::Observed,
        words::standing(checked, &report.branch.0),
        acts,
    );
    if let Some(revert) = &checked.reverted {
        let said = text("patch-ledger-reverted").to_owned();
        finding(ui, Evidence::Inferred, (said, Some(revert)), acts);
    }
    if let Standing::Rewritten(now) = &checked.standing
        && ui
            .small_button(text("patch-ledger-follow"))
            .on_hover_text(text("patch-ledger-follow-tip"))
            .clicked()
    {
        acts.push(act(Act::Change(Change::Follow {
            id: entry.id,
            was: entry.commit.clone(),
            commit: now.hash.clone(),
        })));
    }
    if let Some(error) = &checked.error {
        ui.label(RichText::new(error).color(t.danger));
    }
    let Upstream::At { name: upstream, .. } = &report.upstream else {
        return;
    };
    for sign in &checked.signs {
        finding(ui, sign.evidence(), words::sign(sign, upstream), acts);
    }
    if let Some(applying) = &checked.applying {
        let evidence = match applying {
            Applying::Unsure(_) => Evidence::Unknown,
            _ => Evidence::Observed,
        };
        finding(
            ui,
            evidence,
            (words::applying(applying, upstream), None),
            acts,
        );
        if let Applying::Conflicts(files) = applying {
            conflicts(ui, files, acts);
        }
    }
}

fn finding(ui: &mut Ui, evidence: Evidence, said: Said<'_>, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let color = match evidence {
        Evidence::Observed => t.accent,
        Evidence::Inferred => t.warning,
        Evidence::Unknown => t.text_faint,
    };
    let (said, commit) = said;
    ui.horizontal_wrapped(|ui| {
        let (rect, mark) = ui.allocate_exact_size(egui::vec2(16.0, 12.0), egui::Sense::hover());
        common::paint_mark(ui, rect, common::evidence_line(evidence, color));
        mark.on_hover_text(text(match evidence {
            Evidence::Observed => "patch-ledger-observed",
            Evidence::Inferred => "patch-ledger-inferred",
            Evidence::Unknown => "patch-ledger-unknown",
        }));
        ui.label(RichText::new(said).size(12.0).color(t.text_dim));
        if let Some(commit) = commit {
            let title = RichText::new(&commit.summary).size(12.0);
            if ui.link(title).on_hover_text(short(&commit.hash)).clicked() {
                acts.push(Action::SelectHash(commit.hash.clone()));
            }
        }
    });
}

/// The conflicting files, each with the upstream commits behind it.
fn conflicts(ui: &mut Ui, files: &[Conflict], acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    ui.indent("patch-ledger-conflicts", |ui| {
        for file in files.iter().take(SHOWN_FILES) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&file.path).monospace().size(12.0))
                    .on_hover_text(file.kinds.join(", "));
                if !file.changed_by.is_empty() {
                    let said = RichText::new(text("patch-ledger-changed-by"));
                    ui.label(said.size(11.5).color(t.text_faint));
                }
                for commit in &file.changed_by {
                    commit_link(ui, &commit.hash, &commit.summary, acts);
                }
            });
        }
        let more = files.len().saturating_sub(SHOWN_FILES);
        if more > 0 {
            ui.label(message("patch-ledger-more", &[("count", more.into())]));
        }
    });
}

fn unrecorded(ui: &mut Ui, commits: &[Brief], acts: &mut Vec<Action>) {
    if commits.is_empty() {
        return;
    }
    ui.add_space(10.0);
    let title = message(
        "patch-ledger-unrecorded",
        &[("count", commits.len().into())],
    );
    egui::CollapsingHeader::new(title)
        .id_salt("patch-ledger-unrecorded")
        .show(ui, |ui| {
            for commit in commits {
                ui.horizontal(|ui| {
                    let record = ui.small_button(text("patch-ledger-record"));
                    let args = [
                        ("commit", short(&commit.hash).into()),
                        ("summary", commit.summary.as_str().into()),
                    ];
                    let name = message("patch-ledger-record-name", &args);
                    a11y(&record, WidgetType::Button, name);
                    if record.clicked() {
                        let (hash, title) = (commit.hash.clone(), commit.summary.clone());
                        acts.push(act(Act::Record(hash, title)));
                    }
                    commit_link(ui, &commit.hash, &commit.author, acts);
                    ui.add(egui::Label::new(&commit.summary).truncate());
                });
            }
        });
}

/// The patches as a table; a click opens one's form.
fn as_table(ui: &mut Ui, entries: &[Entry], report: Option<&Report>, acts: &mut Vec<Action>) {
    let widths = [90.0, 80.0, 260.0, 170.0];
    let header = [
        "patch-ledger-status",
        "patch-ledger-commit",
        "patch-ledger-purpose",
        "patch-ledger-column-flags",
        "patch-ledger-column-evidence",
    ];
    let header: Vec<String> = header.iter().map(|id| text(id).to_owned()).collect();
    common::table_row(ui, &widths, &header, true, false);
    for entry in entries {
        let (mut flags, mut evidence) = (Vec::new(), Vec::new());
        if let Some(report) = report
            && let Some(checked) = found(report, entry)
        {
            flags.extend(checked.flags(entry.status).into_iter().map(flag_word));
            evidence.push(words::standing(checked, &report.branch.0).0);
            if checked.reverted.is_some() {
                evidence.push(text("patch-ledger-reverted").to_owned());
            }
            if let Upstream::At { name, .. } = &report.upstream {
                evidence.extend(checked.signs.iter().map(|s| words::sign(s, name).0));
                evidence.extend(checked.applying.iter().map(|a| words::applying(a, name)));
            }
        }
        let cells = [
            status_word(entry.status).to_owned(),
            short(&entry.commit).to_owned(),
            entry.purpose.clone(),
            flags.join(", "),
            evidence.join("; "),
        ];
        if common::table_row(ui, &widths, &cells, false, false)
            .on_hover_text(evidence.join("\n"))
            .clicked()
        {
            acts.push(act(Act::Edit(entry.id)));
        }
    }
}
