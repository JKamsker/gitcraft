//! The checklist of _Select stale or merged branches…_: the branches grouped by why they could
//! go, narrowed by a filter for a long list.

use egui::{RichText, Ui};

use crate::repo::branch_cleanup::Candidate;
use crate::theme::{self, Tokens};

/// More branches than this get a filter field.
pub(super) const FILTER_FROM: usize = 10;

/// A section of the checklist: a merged branch is under _Merged_ whatever else it is, then one
/// deleted on its remote under that.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    Merged,
    Gone,
    Stale,
}

impl Group {
    const ALL: [Group; 3] = [Group::Merged, Group::Gone, Group::Stale];

    fn of(c: &Candidate) -> Group {
        if c.preselected() {
            Group::Merged
        } else if c.upstream_gone() {
            Group::Gone
        } else {
            Group::Stale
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
pub(super) fn select_buttons(ui: &mut Ui, rows: &mut [(Candidate, bool)], filter: &str) {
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
pub(super) fn checklist(ui: &mut Ui, rows: &mut [(Candidate, bool)], filter: &str, t: &Tokens) {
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
    use crate::repo::dialogs::cleanup::tests::candidate;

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
        let mut rows: Vec<(Candidate, bool)> = ["fix/s01-audit", "t3/enforce", "FIX/s02-wire"]
            .map(|name| (gone(name), false))
            .into();
        let ticked = |rows: &[(Candidate, bool)]| -> Vec<String> {
            rows.iter()
                .filter(|(_, on)| *on)
                .map(|(c, _)| c.name.clone())
                .collect()
        };
        tick_shown(&mut rows, " fix/ ", true);
        assert_eq!(ticked(&rows), ["fix/s01-audit", "FIX/s02-wire"]);
        tick_shown(&mut rows, "s02", false);
        assert_eq!(ticked(&rows), ["fix/s01-audit"]);
    }
}
