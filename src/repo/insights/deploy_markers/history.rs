//! What an environment ran before its current deployment, in the marker's tooltip and menu:
//! the earlier successful deployments, and which deployments were rollbacks. Read as a second
//! step, once the markers are drawn.
//!
//! A deployment is a rollback when its commit is an ancestor of the different commit deployed
//! before it, as the repository's own history says. A commit that isn't here, a history cut
//! short, or deployments that finished in another order than they were created (a manual job run
//! late) leave it unknown; nothing is fetched to find out.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use egui::Ui;

use super::model::{Marker, same};
use crate::ci::Project;
use crate::ci::deployments::{Deployment, Deployments, history};
use crate::i18n::{message, text};
use crate::insights::deploy::{descends, here, shallow};
use crate::menu_item::{MenuItem, group_named};
use crate::repo::Action;

/// So many earlier deployments are listed in a tooltip; the menu lists them all.
const MAX_IN_TOOLTIP: usize = 3;

/// What an environment ran before its current deployment, as far as it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct History {
    /// How the current deployment's commit relates to the one deployed before it.
    pub(super) change: Option<Change>,
    /// The successful deployments before it, newest first.
    pub(super) earlier: Vec<Earlier>,
    /// Older ones may exist that weren't read.
    pub(super) cut: bool,
    /// Why some that may matter are missing, when they are.
    pub(super) why: Option<String>,
}

/// A successful deployment before an environment's current one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Earlier {
    pub(super) deployment: Deployment,
    /// Whether its commit is in this repository.
    pub(super) present: bool,
    pub(super) change: Option<Change>,
}

/// How a deployment's commit relates to the different one deployed before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    /// The commit deployed before.
    pub(super) from: String,
    /// Whether that one already contained the commit (`None`: it can't be told).
    pub(super) rollback: Option<bool>,
}

/// What earlier reads found that no longer changes: kept for the tab, so that reading the
/// markers again asks the forge and Git only about what is new.
#[derive(Clone, Debug, Default)]
pub(super) struct Memory {
    statuses: history::Memory,
    /// Commits found in the repository.
    here: HashSet<String>,
    /// For two commits, whether the second is the first or descends from it.
    contained: HashMap<(String, String), bool>,
}

/// How the commit of each of `list`, an environment's deployments (newest first), relates to
/// the nearest different one before it; `None` where there is none. `repeats`: further ones of
/// the same commits. `ancestor(a, b)`: whether `a` is an ancestor of `b`.
fn changes(
    list: &[&Deployment],
    repeats: &[Deployment],
    ancestor: impl Fn(&str, &str) -> Option<bool>,
) -> Vec<Option<Change>> {
    let change = |(i, d): (usize, &&Deployment)| {
        let from = list[i + 1..].iter().find(|b| !same(&b.sha, &d.sha))?;
        let others = list.iter().copied().chain(repeats);
        let ordered = finished_last_before(others, d, from);
        Some(Change {
            from: from.sha.clone(),
            rollback: ordered.then(|| ancestor(&d.sha, &from.sha)).flatten(),
        })
    };
    list.iter().enumerate().map(change).collect()
}

/// Whether nothing in `others` says that `from` wasn't what ran before `d`: records come in
/// the order they were created, so `from` may have finished after `d`, or another commit's
/// deployment between the two.
fn finished_last_before<'a>(
    mut others: impl Iterator<Item = &'a Deployment>,
    d: &Deployment,
    from: &Deployment,
) -> bool {
    let (Some(start), Some(end)) = (from.reported, d.reported) else {
        return true;
    };
    let between = |other: &Deployment| {
        let other_commit = !same(&other.sha, &d.sha) && !same(&other.sha, &from.sha);
        other_commit && other.reported.is_some_and(|at| start < at && at <= end)
    };
    start <= end && !others.any(between)
}

/// The deployments of `markers` that something ran before: environments first, then previews.
pub(super) fn subjects(markers: &[Marker]) -> Vec<Deployment> {
    let (previews, named): (Vec<&Marker>, Vec<&Marker>) = markers
        .iter()
        .filter(|m| m.succeeded)
        .partition(|m| m.preview);
    let all = named.into_iter().chain(previews);
    all.map(|m| m.deployment.clone()).collect()
}

/// Reads what ran before each of `current`, the environments' deployments (the ones that
/// matter most first): by the id of the deployment it precedes.
pub(super) fn read(
    repo: &Path,
    project: &Project,
    recorded: &Deployments,
    current: &[Deployment],
    memory: &mut Memory,
) -> HashMap<u64, History> {
    let ids: Vec<u64> = current.iter().map(|d| d.id).collect();
    let past = history::read(repo, project, recorded, &ids, &mut memory.statuses);
    let (found, decided) = (
        RefCell::new(&mut memory.here),
        RefCell::new(&mut memory.contained),
    );
    let present = |sha: &str| {
        let known = found.borrow().contains(sha);
        let here = known || here(repo, sha);
        if here && !known {
            found.borrow_mut().insert(sha.to_owned());
        }
        here
    };
    let cut_short = OnceCell::new();
    let ancestor = |commit: &str, deployed: &str| {
        if !present(commit) || !present(deployed) {
            return None;
        }
        let pair = (commit.to_owned(), deployed.to_owned());
        let known = decided.borrow().get(&pair).copied();
        if known.is_some() {
            return known;
        }
        let contained = descends(repo, commit, deployed)?;
        // A history cut short can't tell "no" from "cut off".
        if !contained && *cut_short.get_or_init(|| shallow(repo)) {
            return None;
        }
        decided.borrow_mut().insert(pair, contained);
        Some(contained)
    };
    let place = |past: history::Past| {
        let d = current.iter().find(|d| d.id == past.current)?;
        Some((d.id, placed(d, past, &present, &ancestor)))
    };
    past.into_iter().filter_map(place).collect()
}

/// What ran before `current`, with the rollbacks worked out.
fn placed(
    current: &Deployment,
    past: history::Past,
    present: impl Fn(&str) -> bool,
    ancestor: impl Fn(&str, &str) -> Option<bool>,
) -> History {
    let list: Vec<&Deployment> = std::iter::once(current).chain(&past.earlier).collect();
    let mut changes = changes(&list, &past.repeats, ancestor);
    let earlier = changes.split_off(1);
    let mut change = changes.pop().flatten();
    if let Some(replaced) = past.replaced {
        change = Some(Change {
            from: replaced.sha,
            rollback: None,
        });
    }
    let place = |(deployment, change): (Deployment, Option<Change>)| Earlier {
        present: present(&deployment.sha),
        deployment,
        change,
    };
    History {
        change,
        earlier: past.earlier.into_iter().zip(earlier).map(place).collect(),
        cut: past.cut,
        why: past.why,
    }
}

/// Whether the marker's own deployment was a rollback, when it was or can't be told.
pub(super) fn rollback_line(m: &Marker) -> Option<String> {
    let change = m.history.as_ref()?.change.as_ref()?;
    let id = match change.rollback {
        Some(true) => "graph-deployments-rollback",
        Some(false) => return None,
        None => "graph-deployments-rollback-unknown",
    };
    let from = crate::repo::short(&change.from).to_owned();
    Some(message(id, &[("from", from.into())]))
}

/// The tooltip's lines on what ran there before.
pub(super) fn lines(m: &Marker, now: i64) -> Vec<String> {
    if !m.succeeded {
        return Vec::new();
    }
    let Some(history) = &m.history else {
        return vec![text("graph-deployments-history-not-read").to_owned()];
    };
    if history.earlier.is_empty() {
        // Most previews are deployed once: not worth a line each.
        let line = (!m.preview).then(|| text("graph-deployments-history-none").to_owned());
        return line.into_iter().collect();
    }
    let mut lines = vec![text("graph-deployments-history").to_owned()];
    let shown = history.earlier.iter().take(MAX_IN_TOOLTIP);
    lines.extend(shown.map(|e| format!("• {}", entry(e, history.cut, now))));
    let more = history.earlier.len().saturating_sub(MAX_IN_TOOLTIP);
    if more > 0 {
        let count = (more as i64).into();
        lines.push(message(
            "graph-deployments-history-more",
            &[("count", count)],
        ));
    }
    lines
}

/// "abc1234 from main, 3 days ago", and that it was a rollback itself, may have been one, or
/// that what ran before it wasn't read (`cut`).
fn entry(e: &Earlier, cut: bool, now: i64) -> String {
    let d = &e.deployment;
    let age = match d.created.or(d.reported) {
        Some(at) => crate::git::relative_time(at, now),
        None => text("graph-deployments-history-undated").to_owned(),
    };
    let label = message(
        "graph-deployments-history-entry",
        &[
            ("sha", crate::repo::short(&d.sha).to_owned().into()),
            ("reference", d.reference.clone().into()),
            ("age", age.into()),
        ],
    );
    let id = match e.change.as_ref().map(|c| c.rollback) {
        Some(Some(true)) => "graph-deployments-history-rollback",
        Some(None) => "graph-deployments-history-rollback-unknown",
        None if cut => "graph-deployments-history-oldest",
        Some(Some(false)) | None => return label,
    };
    let from = e.change.as_ref().map_or("", |c| &c.from);
    let from = crate::repo::short(from).to_owned();
    message(id, &[("entry", label.into()), ("from", from.into())])
}

/// The marker's menu of earlier deployments: each selects its commit.
pub(super) fn menu(ui: &mut Ui, m: &Marker, now: i64, acts: &mut Vec<Action>) {
    let Some(history) = m.history.as_ref().filter(|h| !h.earlier.is_empty()) else {
        return;
    };
    let salt = format!("deploy-history-{}", m.environment);
    let label = text("graph-deployments-menu-history");
    group_named(ui, &salt, label, |ui| {
        for e in &history.earlier {
            let missing = (!e.present).then(|| text("graph-deployments-not-here"));
            if MenuItem::new(entry(e, history.cut, now))
                .icon("history")
                .refused(missing)
                .show(ui)
                .on_hover_text(text("graph-deployments-menu-history-tip"))
                .clicked()
            {
                acts.push(Action::SelectHash(e.deployment.sha.clone()));
            }
        }
    });
}

/// `m`, a rollback from `from` that `from` had been a release of.
#[cfg(test)]
pub(super) fn rolled_back_from(mut m: Marker, from: &str) -> Marker {
    let earlier = Deployment {
        sha: from.to_owned(),
        reference: "main".to_owned(),
        ..Deployment::default()
    };
    let past = history::Past {
        earlier: vec![earlier],
        ..history::Past::default()
    };
    m.history = Some(placed(&m.deployment, past, |_| true, |_, _| Some(true)));
    m
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
