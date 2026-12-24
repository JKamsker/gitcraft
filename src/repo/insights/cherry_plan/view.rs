//! The planner's question (which commit, onto which branch) and its answer: the earlier commits
//! with what speaks for each.

use egui::{RichText, Ui};

use super::{Act, Choice, State, act};
use crate::git;
use crate::i18n::{message, text};
use crate::insights::Evidence;
use crate::insights::cherry_plan::{Clue, Earlier, Gap, Landed, Plan, Written};
use crate::repo::insights::common::{self, Mark};
use crate::repo::insights::refs;
use crate::repo::{Action, DiffKey, short};
use crate::theme::Tokens;

/// So many clues of a commit are written out.
const SHOWN_CLUES: usize = 12;

pub(super) fn controls(
    ui: &mut Ui,
    choice: &mut Choice,
    branches: &[String],
    selected: Option<&str>,
    acts: &mut Vec<Action>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let label = ui.label(RichText::new(text("cherry-plan-commit")).size(12.0));
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut choice.commit)
                    .hint_text(text("cherry-plan-commit-hint"))
                    .desired_width(150.0),
            )
            .labelled_by(label.id);
        let entered = crate::a11y::singleline_enter(&field);
        if let Some(hash) = selected.filter(|h| *h != choice.commit.trim())
            && ui
                .button(message(
                    "cherry-plan-use-selected",
                    &[("commit", short(hash).into())],
                ))
                .clicked()
        {
            acts.push(act(Act::Commit(hash.to_owned())));
        }
        ui.label(RichText::new(text("cherry-plan-onto")).size(12.0));
        let target = refs::picker(
            ui,
            "cherry-plan-target",
            text("cherry-plan-target-tip"),
            branches,
            Some(&choice.target),
            git::short_ref(&choice.target),
        );
        if let Some(target) = target {
            acts.push(act(Act::Target(target)));
        }
        let find = ui.button(text("cherry-plan-find")).clicked();
        if (find || entered) && !choice.commit.trim().is_empty() {
            acts.push(act(Act::Commit(choice.commit.trim().to_owned())));
        }
    });
}

pub(super) fn plan(
    ui: &mut Ui,
    state: &State,
    choice: &Choice,
    table: bool,
    acts: &mut Vec<Action>,
) {
    let Some(plan) = state.plan.ready() else {
        return;
    };
    let t = Tokens::get(ui.ctx());
    let mut provenance = plan.provenance.clone();
    if !plan.gaps.is_empty() {
        let gaps: Vec<String> = plan.gaps.iter().map(gap).collect();
        provenance.partial = Some(gaps.join("\n"));
    }
    common::provenance(ui, &provenance);
    ui.add_space(4.0);
    let target = git::short_ref(&plan.target);
    ui.horizontal_wrapped(|ui| {
        commit_link(ui, &plan.commit.hash, acts);
        ui.label(&plan.commit.summary);
    });
    if let Some(landed) = &plan.landed {
        let said = match landed {
            Landed::Itself => message("cherry-plan-landed", &[("target", target.into())]),
            Landed::As(hash) => message(
                "cherry-plan-landed-as",
                &[("target", target.into()), ("commit", short(hash).into())],
            ),
        };
        ui.label(RichText::new(said).color(t.warning));
    }
    if plan.landed == Some(Landed::Itself) {
        return;
    }
    let (suggested, others): (Vec<&Earlier>, Vec<&Earlier>) =
        plan.earlier.iter().partition(|e| e.suggested());
    let (already, others): (Vec<&Earlier>, Vec<&Earlier>) =
        others.into_iter().partition(|e| e.same_there);
    ui.label(RichText::new(summary(plan, suggested.len())).color(t.text_dim));
    ui.label(
        RichText::new(text("cherry-plan-caveat"))
            .size(11.5)
            .color(t.text_faint),
    );
    if !suggested.is_empty() {
        legend(ui, &t);
        ui.horizontal(|ui| {
            for (label, all) in [
                ("cherry-plan-choose-all", true),
                ("cherry-plan-choose-none", false),
            ] {
                let usable = all || !choice.chosen.is_empty();
                if ui
                    .add_enabled(usable, egui::Button::new(text(label)))
                    .clicked()
                {
                    acts.push(act(Act::ChooseAll(all)));
                }
            }
        });
        if table {
            as_table(ui, choice, plan, &suggested, acts);
        } else {
            for earlier in suggested {
                row(ui, choice, earlier, acts);
                clues(ui, plan, earlier, &t, acts);
            }
        }
    }
    for (id, some) in [
        ("cherry-plan-already", already),
        ("cherry-plan-others", others),
    ] {
        if some.is_empty() {
            continue;
        }
        let title = message(id, &[("count", some.len().into())]);
        egui::CollapsingHeader::new(title)
            .id_salt(id)
            .show(ui, |ui| {
                for earlier in some {
                    row(ui, choice, earlier, acts);
                    clues(ui, plan, earlier, &t, acts);
                }
            });
    }
}

fn summary(plan: &Plan, suggested: usize) -> String {
    let missing = plan
        .earlier
        .iter()
        .filter(|e| !e.same_there || e.suggested())
        .count();
    message(
        "cherry-plan-summary",
        &[
            ("count", missing.into()),
            ("target", git::short_ref(&plan.target).into()),
            ("suggested", suggested.into()),
        ],
    )
}

fn gap(gap: &Gap) -> String {
    let (id, count) = match gap {
        Gap::Commits(n) => ("cherry-plan-gap-commits", n),
        Gap::LargeFiles(n) => ("cherry-plan-gap-large", n),
        Gap::Untraced(n) => ("cherry-plan-gap-untraced", n),
        Gap::Unfollowed(n) => ("cherry-plan-gap-unfollowed", n),
        Gap::Shallow => return text("cherry-plan-gap-shallow").to_owned(),
    };
    message(id, &[("count", (*count).into())])
}

fn legend(ui: &mut Ui, t: &Tokens) {
    common::legend(
        ui,
        &[
            (
                common::evidence_line(Evidence::Observed, t.accent),
                text("cherry-plan-legend-observed"),
            ),
            (
                common::evidence_line(Evidence::Inferred, t.warning),
                text("cherry-plan-legend-inferred"),
            ),
        ],
    );
}

/// A commit's hash, which selects it in the graph.
pub(super) fn commit_link(ui: &mut Ui, hash: &str, acts: &mut Vec<Action>) {
    if ui
        .link(RichText::new(short(hash)).monospace())
        .on_hover_text(text("cherry-plan-show-commit"))
        .clicked()
    {
        acts.push(Action::SelectHash(hash.to_owned()));
    }
}

/// A commit with its box.
fn row(ui: &mut Ui, choice: &Choice, earlier: &Earlier, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    let commit = &earlier.commit;
    ui.horizontal(|ui| {
        let mut on = choice.chosen.contains(&commit.hash);
        let label = message(
            "cherry-plan-tick",
            &[
                ("commit", short(&commit.hash).into()),
                ("summary", commit.summary.as_str().into()),
            ],
        );
        let tick = ui.checkbox(&mut on, "").on_hover_text(label.as_str());
        crate::a11y::a11y_selected(&tick, label.as_str(), on);
        if tick.changed() {
            acts.push(act(Act::Toggle(commit.hash.clone())));
        }
        commit_link(ui, &commit.hash, acts);
        if earlier.same_there {
            crate::repo::widgets::chip(ui, text("cherry-plan-same"), t.text_dim)
                .on_hover_text(text("cherry-plan-same-tip"));
        }
        if earlier.suggested() && earlier.weak() {
            crate::repo::widgets::chip(ui, text("cherry-plan-weak"), t.text_dim)
                .on_hover_text(text("cherry-plan-weak-tip"));
        }
        let when = git::relative_time(commit.time, git::now());
        ui.add(egui::Label::new(&commit.summary).truncate())
            .on_hover_text(format!("{} · {when}", commit.author));
    });
}

/// What speaks for a commit, a line each; a click opens what it changed there.
fn clues(ui: &mut Ui, plan: &Plan, earlier: &Earlier, t: &Tokens, acts: &mut Vec<Action>) {
    if earlier.clues.is_empty() {
        return;
    }
    ui.indent(("cherry-plan-clues", &earlier.commit.hash), |ui| {
        for (by, clue) in earlier.clues.iter().take(SHOWN_CLUES) {
            ui.horizontal_wrapped(|ui| {
                let evidence = clue.evidence();
                let color = match evidence {
                    Evidence::Observed => t.accent,
                    _ => t.warning,
                };
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 12.0), egui::Sense::hover());
                let mark: Mark = common::evidence_line(evidence, color);
                common::paint_mark(ui, rect, mark);
                let said = RichText::new(sentence(plan, by, clue)).size(12.0);
                if ui
                    .add(egui::Link::new(said.color(t.text_dim)))
                    .on_hover_text(text("cherry-plan-open-diff"))
                    .clicked()
                {
                    acts.push(Action::OpenDiff(DiffKey::Commit {
                        hash: earlier.commit.hash.clone(),
                        path: there(clue).to_owned(),
                    }));
                }
            });
        }
        let more = earlier.clues.len().saturating_sub(SHOWN_CLUES);
        if more > 0 {
            let said = message("cherry-plan-more", &[("count", more.into())]);
            ui.label(RichText::new(said).size(11.5).color(t.text_faint));
        }
    });
}

/// The file a clue is about, as the commit it speaks for names it.
fn there(clue: &Clue) -> &str {
    match clue {
        Clue::File { path } | Clue::Whole { path } => path,
        Clue::Symbol { defined, .. } => &defined.0,
        Clue::Lines(written) | Clue::Beside(written) => &written.then,
    }
}

fn sentence(plan: &Plan, by: &str, clue: &Clue) -> String {
    let by = short(by);
    let target = git::short_ref(&plan.target);
    let lines = |id: &str, written: &Written| {
        let args = [
            ("path", written.path.as_str().into()),
            ("lines", ranges(&written.lines).into()),
            (
                "count",
                written
                    .lines
                    .iter()
                    .map(|(a, b)| b - a + 1)
                    .sum::<u32>()
                    .into(),
            ),
            ("by", by.into()),
        ];
        message(id, &args)
    };
    match clue {
        Clue::File { path } => message(
            "cherry-plan-clue-file",
            &[
                ("path", path.as_str().into()),
                ("by", by.into()),
                ("target", target.into()),
            ],
        ),
        Clue::Symbol {
            name,
            used,
            defined,
        } => message(
            "cherry-plan-clue-symbol",
            &[
                ("name", name.as_str().into()),
                ("defined", format!("{}:{}", defined.0, defined.1).into()),
                ("used", format!("{}:{}", used.0, used.1).into()),
                ("by", by.into()),
                ("target", target.into()),
            ],
        ),
        Clue::Whole { path } => message(
            "cherry-plan-clue-whole",
            &[("path", path.as_str().into()), ("by", by.into())],
        ),
        Clue::Lines(written) => lines("cherry-plan-clue-lines", written),
        Clue::Beside(written) => lines("cherry-plan-clue-beside", written),
    }
}

/// `3, 7-9`, a few of them.
fn ranges(lines: &[(u32, u32)]) -> String {
    let mut said: Vec<String> = lines
        .iter()
        .take(6)
        .map(|&(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a}-{b}")
            }
        })
        .collect();
    if lines.len() > said.len() {
        said.push("…".to_owned());
    }
    said.join(", ")
}

/// The suggested commits as a table; a click ticks one.
fn as_table(
    ui: &mut Ui,
    choice: &Choice,
    plan: &Plan,
    suggested: &[&Earlier],
    acts: &mut Vec<Action>,
) {
    let widths = [70.0, 80.0, 240.0];
    let header = [
        text("cherry-plan-column-picked"),
        text("cherry-plan-column-commit"),
        text("cherry-plan-column-summary"),
        text("cherry-plan-column-why"),
    ];
    common::table_row(ui, &widths, &header.map(str::to_owned), true, false);
    for earlier in suggested {
        let on = choice.chosen.contains(&earlier.commit.hash);
        let picked = if on {
            "cherry-plan-yes"
        } else {
            "cherry-plan-no"
        };
        let why: Vec<String> = earlier
            .clues
            .iter()
            .take(SHOWN_CLUES)
            .map(|(by, clue)| sentence(plan, by, clue))
            .collect();
        let cells = [
            text(picked).to_owned(),
            short(&earlier.commit.hash).to_owned(),
            earlier.commit.summary.clone(),
            why.join("; "),
        ];
        if common::table_row(ui, &widths, &cells, false, on)
            .on_hover_text(why.join("\n"))
            .clicked()
        {
            acts.push(act(Act::Toggle(earlier.commit.hash.clone())));
        }
    }
}
