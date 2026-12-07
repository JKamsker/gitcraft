//! _Select stale or merged branches…_: a checklist of the branches that could go, each with
//! why, deleted here (and on the remote, if asked) in one undoable go.

use egui::{RichText, Ui};

use super::{Outcome, cancel_button};
use crate::repo::branch_cleanup::Candidate;
use crate::repo::branch_health::Reason;
use crate::repo::sidebar::delete_many;
use crate::repo::{Action, Refresh};
use crate::theme::{self, Tokens};

/// What _Select stale or merged branches…_ opens: the branches, or the worktrees of merged
/// ones (in a window of their own).
pub(crate) enum CleanupAct {
    Branches,
    Worktrees,
}

/// The checklist's state.
pub(crate) struct CleanupDialog {
    /// Each branch offered, and whether it is ticked.
    rows: Vec<(Candidate, bool)>,
    /// Also delete the branches they track on the remote.
    on_remote: bool,
    /// Which are merged was still being read when it opened.
    checking: bool,
    /// Reading which are merged failed.
    error: Option<String>,
    /// Worktrees whose branch is merged: offered in a window of their own.
    worktrees: usize,
    /// Only the branches whose name has this in it are listed (and ticked by _All_).
    filter: String,
}

impl CleanupDialog {
    pub fn new(candidates: Vec<Candidate>, checking: bool, error: Option<String>) -> Self {
        Self {
            rows: candidates
                .into_iter()
                .map(|c| {
                    let ticked = c.preselected();
                    (c, ticked)
                })
                .collect(),
            on_remote: false,
            checking,
            error,
            worktrees: 0,
            filter: String::new(),
        }
    }

    /// How many worktrees of merged branches to offer beside the branches.
    pub(crate) fn offer_worktrees(&mut self, count: usize) {
        self.worktrees = count;
    }

    fn chosen(&self) -> Vec<&Candidate> {
        self.rows
            .iter()
            .filter(|(_, ticked)| *ticked)
            .map(|(c, _)| c)
            .collect()
    }

    /// Whether it opened while which branches are merged was still being read.
    pub(crate) fn is_checking(&self) -> bool {
        self.checking
    }

    /// The ticked branches whose remote branch would go too, and the remotes they are on.
    fn on_remotes(&self) -> (usize, Vec<&str>) {
        let mut remotes: Vec<&str> = Vec::new();
        let mut count = 0;
        for (remote, _, _) in self.chosen().iter().filter_map(|c| c.remote.as_ref()) {
            count += 1;
            if !remotes.contains(&remote.as_str()) {
                remotes.push(remote);
            }
        }
        (count, remotes)
    }

    /// The operation deleting the ticked branches.
    pub(crate) fn action(&self) -> Option<Action> {
        let chosen = self.chosen();
        if chosen.is_empty() {
            return None;
        }
        let (there, remotes) = self.on_remotes();
        let on_remote = self.on_remote && there > 0;
        let (ops, undo) = delete_many(&chosen, on_remote);
        Some(Action::UndoableOps {
            label: delete_label(chosen.len(), on_remote.then_some((there, &remotes[..]))),
            ops,
            refresh: Refresh::All,
            undo,
        })
    }
}

/// "3 branches", "1 branch".
fn branches(count: usize) -> String {
    if count == 1 {
        crate::i18n::text("repo-core-1269").to_owned()
    } else {
        crate::i18n::message("repo-core-1270", &[("count", (count).into())])
    }
}

/// What the button and the undo entry say: "Delete 3 branches", "Delete 3 branches (1 on
/// origin too)".
fn delete_label(count: usize, there: Option<(usize, &[&str])>) -> String {
    match there {
        Some((n, remotes)) => crate::i18n::message(
            "repo-core-1271",
            &[
                ("count", branches(count).to_string().into()),
                ("n", (n).into()),
                ("remotes", remotes.join(", ").to_string().into()),
            ],
        ),
        None => crate::i18n::message(
            "repo-core-1272",
            &[("count", branches(count).to_string().into())],
        ),
    }
}

pub(super) fn cleanup(ui: &mut Ui, dialog: &mut CleanupDialog) -> Outcome {
    let t = Tokens::get(ui.ctx());
    ui.set_width(560.0);
    ui.label(RichText::new(crate::i18n::text("repo-core-1273")).font(theme::semibold(15.0)));
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(RichText::new(crate::i18n::text("repo-core-1274")).color(t.text_dim))
            .wrap(),
    );
    if let Some(e) = &dialog.error {
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(e).color(t.danger)).wrap());
    } else if dialog.checking {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(crate::spinner::Spinner::new());
            ui.label(RichText::new(crate::i18n::text("repo-core-1275")).color(t.text_dim));
        });
    }
    ui.add_space(10.0);
    if worktrees_offer(ui, dialog.worktrees, &t) {
        let act = CleanupAct::Worktrees;
        return Outcome::Done(Box::new(Action::Cleanup(act)));
    }
    if dialog.rows.is_empty() {
        if !dialog.checking {
            ui.label(crate::i18n::text("repo-core-1276"));
        }
        ui.add_space(14.0);
        return if cancel_button(ui) {
            Outcome::Cancel
        } else {
            Outcome::Open
        };
    }
    // A long list is narrowed by name, such as every `fix/s…` branch.
    if dialog.rows.len() > FILTER_FROM {
        ui.add(
            egui::TextEdit::singleline(&mut dialog.filter)
                .hint_text(crate::i18n::text("cleanup-filter"))
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
    }
    select_buttons(ui, &mut dialog.rows, &dialog.filter);
    checklist(ui, &mut dialog.rows, &dialog.filter, &t);
    let count = dialog.chosen().len();
    let (there, remotes) = dialog.on_remotes();
    let remotes: Vec<String> = remotes.into_iter().map(str::to_owned).collect();
    let remotes: Vec<&str> = remotes.iter().map(String::as_str).collect();
    ui.add_space(8.0);
    let also = if remotes.is_empty() {
        crate::i18n::text("repo-core-1277").to_owned()
    } else {
        crate::i18n::message(
            "repo-core-1278",
            &[
                ("there", branches(there).to_string().into()),
                ("remotes", remotes.join(", ").to_string().into()),
            ],
        )
    };
    ui.add_enabled(there > 0, egui::Checkbox::new(&mut dialog.on_remote, also))
        .on_hover_text(crate::i18n::text("repo-core-1279"))
        .on_disabled_hover_text(crate::i18n::text("repo-core-1280"));
    ui.add_space(14.0);
    let on_remote = (dialog.on_remote && there > 0).then_some((there, &remotes[..]));
    let mut outcome = Outcome::Open;
    ui.horizontal(|ui| {
        let danger = egui::Button::new(
            RichText::new(delete_label(count, on_remote))
                .color(egui::Color32::WHITE)
                .font(theme::medium(12.5)),
        )
        .fill(t.danger)
        .min_size(egui::vec2(90.0, 30.0));
        if ui.add_enabled(count > 0, danger).clicked()
            && let Some(action) = dialog.action()
        {
            outcome = Outcome::Done(Box::new(action));
        }
        if cancel_button(ui) {
            outcome = Outcome::Cancel;
        }
    });
    outcome
}

/// "2 worktrees belong to merged branches" and the button that reviews them (the branches
/// checked out there are not offered above until their worktree is gone); whether clicked.
fn worktrees_offer(ui: &mut Ui, count: usize, t: &Tokens) -> bool {
    if count == 0 {
        return false;
    }
    let mut clicked = false;
    egui::Frame::new()
        .fill(t.accent.gamma_multiply(0.10))
        .corner_radius(t.radius_sm)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::message(
                    "worktree-cleanup-offer",
                    &[("count", count.into())],
                ));
                clicked = ui
                    .button(crate::i18n::text("worktree-cleanup-offer-button"))
                    .clicked();
            });
        });
    ui.add_space(8.0);
    clicked
}

/// More branches than this get a filter field.
const FILTER_FROM: usize = 10;

/// A section of the checklist: branches are under the first reason they could go for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    Merged,
    Gone,
    Stale,
}

impl Group {
    const ALL: [Group; 3] = [Group::Merged, Group::Gone, Group::Stale];

    fn of(c: &Candidate) -> Group {
        match c.reasons.first() {
            Some(Reason::Merged(_)) => Group::Merged,
            Some(Reason::UpstreamGone) => Group::Gone,
            _ => Group::Stale,
        }
    }

    /// "Deleted on the remote (46)".
    fn title(self, count: usize) -> String {
        let key = match self {
            Group::Merged => "cleanup-group-merged",
            Group::Gone => "cleanup-group-gone",
            Group::Stale => "cleanup-group-stale",
        };
        crate::i18n::message(key, &[("count", count.into())])
    }
}

/// Whether `c` is listed with `filter` typed: its name has it, in any case.
fn shown(c: &Candidate, filter: &str) -> bool {
    let filter = filter.trim();
    filter.is_empty() || c.name.to_lowercase().contains(&filter.to_lowercase())
}

/// Ticks (or clears) every branch listed with `filter`, leaving the others as they are.
fn tick_shown(rows: &mut [(Candidate, bool)], filter: &str, on: bool) {
    rows.iter_mut()
        .filter(|(c, _)| shown(c, filter))
        .for_each(|(_, ticked)| *ticked = on);
}

/// How many are ticked, then _All_ and _None_ for the branches listed.
fn select_buttons(ui: &mut Ui, rows: &mut [(Candidate, bool)], filter: &str) {
    ui.horizontal(|ui| {
        let ticked = rows.iter().filter(|(_, on)| *on).count();
        ui.label(crate::i18n::message(
            "repo-core-1281",
            &[
                ("ticked", format!("{}", ticked).into()),
                ("count", (rows.len()).into()),
            ],
        ));
        if ui
            .small_button(crate::i18n::text("repo-core-1282"))
            .clicked()
        {
            tick_shown(rows, filter, true);
        }
        if ui
            .small_button(crate::i18n::text("repo-core-1283"))
            .clicked()
        {
            tick_shown(rows, filter, false);
        }
    });
    ui.add_space(4.0);
}

/// The branches listed, by why they could go: each group with a box that ticks all of it,
/// then a line per branch. As tall as half the window, so a long list needs little scrolling.
fn checklist(ui: &mut Ui, rows: &mut [(Candidate, bool)], filter: &str, t: &Tokens) {
    let height = (ui.ctx().content_rect().height() * 0.5).max(300.0);
    egui::ScrollArea::vertical()
        .id_salt("cleanup-checklist")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut any = false;
            for group in Group::ALL {
                let listed: Vec<usize> = (0..rows.len())
                    .filter(|&i| Group::of(&rows[i].0) == group && shown(&rows[i].0, filter))
                    .collect();
                if listed.is_empty() {
                    continue;
                }
                if any {
                    ui.add_space(6.0);
                }
                any = true;
                let ticked = listed.iter().filter(|&&i| rows[i].1).count();
                let mut all = ticked == listed.len();
                let title = RichText::new(group.title(listed.len())).font(theme::semibold(12.5));
                let header = egui::Checkbox::new(&mut all, title)
                    .indeterminate(ticked > 0 && ticked < listed.len());
                if ui.add(header).changed() {
                    listed.iter().for_each(|&i| rows[i].1 = all);
                }
                for &i in &listed {
                    let (c, on) = &mut rows[i];
                    branch_row(ui, c, on, t);
                }
            }
            if !any {
                ui.label(RichText::new(crate::i18n::text("cleanup-no-match")).color(t.text_dim));
            }
        });
}

/// One line: the box, the name (clicking it ticks too), and why beyond its group, with its
/// remote branch.
fn branch_row(ui: &mut Ui, c: &Candidate, on: &mut bool, t: &Tokens) {
    // The group's title already says it is deleted on the remote.
    let skip = usize::from(Group::of(c) == Group::Gone);
    let mut why: Vec<String> = c.reasons.iter().skip(skip).map(|r| r.describe()).collect();
    if let Some((remote, name, _)) = &c.remote {
        why.push(crate::i18n::message(
            "repo-core-1285",
            &[
                ("remote", remote.to_string().into()),
                ("name", name.to_string().into()),
            ],
        ));
    }
    let why = why.join(" · ");
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.checkbox(on, "");
        let small = egui::TextStyle::Small.resolve(ui.style());
        let why_w = ui
            .painter()
            .layout_no_wrap(why.clone(), small, t.text_dim)
            .size()
            .x;
        let room = ui.available_width();
        let name = ui
            .scope(|ui| {
                ui.set_max_width((room - why_w - 8.0).max(room * 0.55));
                ui.add(
                    egui::Label::new(RichText::new(&c.name).font(theme::medium(12.5)))
                        .truncate()
                        .sense(egui::Sense::click()),
                )
            })
            .inner;
        if name.on_hover_text(format!("{}\n{why}", c.name)).clicked() {
            *on = !*on;
        }
        if !why.is_empty() {
            ui.add(egui::Label::new(RichText::new(&why).color(t.text_dim).small()).truncate());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::branch_health::{Merged, Reason};

    fn candidate(name: &str, reasons: Vec<Reason>, remote: bool) -> Candidate {
        Candidate {
            name: name.to_owned(),
            target: "a".repeat(40),
            remote: remote.then(|| ("origin".to_owned(), name.to_owned(), "b".repeat(40))),
            track: Vec::new(),
            reasons,
        }
    }

    #[test]
    fn only_merged_ones_start_ticked() {
        let merged = Reason::Merged(Merged::Into("main".to_owned()));
        let dialog = CleanupDialog::new(
            vec![
                candidate("done", vec![merged], true),
                candidate("old", vec![Reason::Stale(200)], false),
                candidate("gone", vec![Reason::UpstreamGone], false),
                candidate(
                    "gone-old",
                    vec![Reason::UpstreamGone, Reason::Stale(99)],
                    false,
                ),
            ],
            false,
            None,
        );
        let ticked: Vec<&str> = dialog.chosen().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(ticked, ["done"]);
    }

    #[test]
    fn nothing_ticked_deletes_nothing() -> Result<(), String> {
        let mut dialog = CleanupDialog::new(
            vec![candidate("x", vec![Reason::Stale(100)], false)],
            false,
            None,
        );
        assert!(dialog.action().is_none());
        dialog.rows[0].1 = true;
        // The remote box is only for branches on a remote.
        dialog.on_remote = true;
        let Some(Action::UndoableOps { label, ops, .. }) = dialog.action() else {
            return Err("no delete".to_owned());
        };
        assert_eq!(label, "Delete 1 branch");
        assert!(!ops.iter().any(|op| op.first().is_some_and(|a| a == "push")));
        Ok(())
    }

    /// Worktrees of merged branches are offered beside the branches (#213), even with no
    /// branch to delete, and the button opens their review.
    #[test]
    fn worktrees_of_merged_branches_are_offered() {
        use egui_kittest::kittest::Queryable;
        let mut dialog = CleanupDialog::new(Vec::new(), false, None);
        dialog.offer_worktrees(2);
        let mut opened = false;
        let mut styled = false;
        let mut h = egui_kittest::Harness::new_ui(|ui| {
            if !std::mem::replace(&mut styled, true) {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            if let Outcome::Done(action) = cleanup(ui, &mut dialog) {
                opened |= matches!(*action, Action::Cleanup(CleanupAct::Worktrees));
            }
        });
        h.run();
        h.get_by_label_contains("2 worktrees have a merged branch")
            .rect();
        h.get_by_label("Review worktree cleanup…").click();
        h.run();
        drop(h);
        assert!(opened);
    }

    #[test]
    fn branches_are_grouped_by_their_first_reason() {
        let merged = Reason::Merged(Merged::Into("main".to_owned()));
        let gone_and_old = vec![Reason::UpstreamGone, Reason::Stale(99)];
        assert_eq!(
            Group::of(&candidate("a", vec![merged, Reason::UpstreamGone], false)),
            Group::Merged
        );
        assert_eq!(Group::of(&candidate("b", gone_and_old, false)), Group::Gone);
        assert_eq!(
            Group::of(&candidate("c", vec![Reason::Stale(120)], false)),
            Group::Stale
        );
    }

    /// _All_ with `fix/` typed ticks every `fix/…` branch, and no other.
    #[test]
    fn all_and_none_only_touch_the_branches_listed() {
        let gone = |name| candidate(name, vec![Reason::UpstreamGone], false);
        let mut dialog = CleanupDialog::new(
            vec![gone("fix/s01-audit"), gone("t3/enforce"), gone("FIX/s02-wire")],
            false,
            None,
        );
        dialog.filter = " fix/ ".to_owned();
        tick_shown(&mut dialog.rows, &dialog.filter, true);
        let ticked: Vec<&str> = dialog.chosen().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(ticked, ["fix/s01-audit", "FIX/s02-wire"]);
        dialog.filter = "s02".to_owned();
        tick_shown(&mut dialog.rows, &dialog.filter, false);
        let ticked: Vec<&str> = dialog.chosen().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(ticked, ["fix/s01-audit"]);
    }

    #[test]
    fn labels_count_the_branches() {
        assert_eq!(delete_label(1, None), "Delete 1 branch");
        assert_eq!(
            delete_label(12, Some((1, &["origin"]))),
            "Delete 12 branches (1 on origin too)"
        );
        assert_eq!(
            delete_label(3, Some((2, &["origin", "fork"]))),
            "Delete 3 branches (2 on origin, fork too)"
        );
    }
}
