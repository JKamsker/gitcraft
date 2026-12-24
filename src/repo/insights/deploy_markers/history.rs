//! What an environment ran before its current deployment, in the marker's tooltip and menu:
//! the earlier successful deployments, and which deployments were rollbacks.
//!
//! A deployment is a rollback when its commit is an ancestor of the different commit deployed
//! before it, as the repository's own history says. A commit that isn't here, or a history cut
//! short, leaves it unknown; nothing is fetched to find out.

use std::collections::HashMap;
use std::path::Path;

use egui::Ui;

use super::model::{Marker, Read, present, same};
use crate::ci::Project;
use crate::ci::deployments::{Deployment, Deployments, history};
use crate::i18n::{message, text};
use crate::menu_item::{MenuItem, group_named};
use crate::repo::Action;

/// So many earlier deployments are listed in a tooltip; the menu lists them all.
const MAX_IN_TOOLTIP: usize = 3;
/// So many earlier deployments are kept for all the environments together: each is looked up
/// in the repository.
const MAX_KEPT: usize = 40;

/// A successful deployment before an environment's current one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Earlier {
    pub(crate) deployment: Deployment,
    /// Whether its commit is in this repository.
    pub(crate) present: bool,
    pub(crate) change: Option<Change>,
}

/// How a deployment's commit relates to the different one deployed before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    /// The commit deployed before.
    pub(crate) from: String,
    /// Whether that one already contained the commit (`None`: it can't be told).
    pub(crate) rollback: Option<bool>,
}

/// How each of `shas`, deployed one after the other (newest first), relates to the nearest
/// different one before it; `None` where there is none. `ancestor(a, b)`: whether `a` is an
/// ancestor of `b`.
pub(super) fn changes(
    shas: &[&str],
    mut ancestor: impl FnMut(&str, &str) -> Option<bool>,
) -> Vec<Option<Change>> {
    shas.iter()
        .enumerate()
        .map(|(i, sha)| {
            let from = shas[i + 1..].iter().find(|s| !same(s, sha))?;
            Some(Change {
                from: (*from).to_owned(),
                rollback: ancestor(sha, from),
            })
        })
        .collect()
}

/// Adds their earlier deployments to the markers of `read`: environments first, then previews.
/// `known`: deployments found successful by the read before.
pub(super) fn attach(
    repo: &Path,
    project: &Project,
    recorded: &Deployments,
    known: &[Deployment],
    read: &mut Read,
) {
    let (previews, named): (Vec<&Marker>, Vec<&Marker>) = read
        .markers
        .iter()
        .filter(|m| m.succeeded)
        .partition(|m| m.preview);
    let current: Vec<u64> = named
        .iter()
        .chain(&previews)
        .map(|m| m.deployment.id)
        .collect();
    let found = history::read(repo, project, recorded, &current, known);
    read.partial.extend(found.partial);
    let mut earlier = found.deployments;
    if earlier.len() > MAX_KEPT {
        earlier.truncate(MAX_KEPT);
        read.partial
            .push(format!("only {MAX_KEPT} earlier deployments are listed"));
    }
    place(&mut read.markers, earlier, |sha| present(repo, sha), {
        |commit, deployed| crate::insights::deploy::contains(repo, commit, deployed)
    });
}

/// Puts each of `earlier` with its environment's marker, and works out the rollbacks.
pub(super) fn place(
    markers: &mut [Marker],
    earlier: Vec<Deployment>,
    here: impl Fn(&str) -> bool,
    ancestor: impl Fn(&str, &str) -> Option<bool>,
) {
    let mut looked_up: HashMap<String, bool> = HashMap::new();
    for deployment in earlier {
        let Some(marker) = markers
            .iter_mut()
            .find(|m| m.succeeded && m.environment == deployment.environment)
        else {
            continue;
        };
        let present = *looked_up
            .entry(deployment.sha.clone())
            .or_insert_with(|| here(&deployment.sha));
        marker.earlier.push(Earlier {
            deployment,
            present,
            change: None,
        });
    }
    for marker in markers {
        let shas: Vec<&str> = std::iter::once(marker.deployment.sha.as_str())
            .chain(marker.earlier.iter().map(|e| e.deployment.sha.as_str()))
            .collect();
        let mut found = changes(&shas, &ancestor).into_iter();
        marker.change = found.next().flatten();
        for (e, change) in marker.earlier.iter_mut().zip(found) {
            e.change = change;
        }
    }
}

/// The deployments of `markers` known to have succeeded, not to be asked for again.
pub(super) fn known(markers: &[Marker]) -> Vec<Deployment> {
    markers
        .iter()
        .filter(|m| m.succeeded)
        .flat_map(|m| std::iter::once(&m.deployment).chain(m.earlier.iter().map(|e| &e.deployment)))
        .cloned()
        .collect()
}

/// Whether the marker's own deployment was a rollback, when it was or can't be told.
pub(super) fn rollback_line(m: &Marker) -> Option<String> {
    let change = m.change.as_ref()?;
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
    if m.earlier.is_empty() {
        // Most previews are deployed once: not worth a line each.
        let line = (!m.preview).then(|| text("graph-deployments-history-none").to_owned());
        return line.into_iter().collect();
    }
    let mut lines = vec![text("graph-deployments-history").to_owned()];
    let shown = m.earlier.iter().take(MAX_IN_TOOLTIP);
    lines.extend(shown.map(|e| format!("• {}", entry(e, now))));
    let more = m.earlier.len().saturating_sub(MAX_IN_TOOLTIP);
    if more > 0 {
        let count = (more as i64).into();
        lines.push(message(
            "graph-deployments-history-more",
            &[("count", count)],
        ));
    }
    lines
}

/// "abc1234 from main, 3 days ago", and whether it was a rollback itself.
fn entry(e: &Earlier, now: i64) -> String {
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
    match &e.change {
        Some(Change {
            from,
            rollback: Some(true),
        }) => message(
            "graph-deployments-history-rollback",
            &[
                ("entry", label.into()),
                ("from", crate::repo::short(from).to_owned().into()),
            ],
        ),
        _ => label,
    }
}

/// The marker's menu of earlier deployments: each selects its commit.
pub(super) fn menu(ui: &mut Ui, m: &Marker, now: i64, acts: &mut Vec<Action>) {
    if m.earlier.is_empty() {
        return;
    }
    let salt = format!("deploy-history-{}", m.environment);
    let label = text("graph-deployments-menu-history");
    group_named(ui, &salt, label, |ui| {
        for e in &m.earlier {
            let missing = (!e.present).then(|| text("graph-deployments-not-here"));
            if MenuItem::new(entry(e, now))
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

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
