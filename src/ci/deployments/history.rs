//! The successful deployments of an environment before its current one. GitHub adds an
//! `inactive` status to a deployment another one replaces, and some tools add it to failed ones
//! too: a deployment counts here only when a `success` is among its statuses. GitLab keeps the
//! status each deployment ended with, so nothing more is asked of it.

use std::path::Path;

use super::{DeployState, Deployment, Deployments, github_state, json, take_status};
use crate::ci::Project;
use crate::forge::{self, Forge};
use crate::pull_request::at;

/// So many deployments before an environment's current one are looked at.
const MAX_EARLIER: usize = 5;
/// So many deployments' statuses are read for all the environments together.
const MAX_STATUS_READS: usize = 20;

/// The earlier successful deployments found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Earlier {
    /// Newest first within an environment, without a gap: where reading stopped, the older
    /// ones of that environment are left out.
    pub deployments: Vec<Deployment>,
    /// Why some are missing, when they are.
    pub partial: Option<String>,
}

/// The successful deployments before each of `current` (ids in `recorded`, the ones that
/// matter most first). `known`: deployments found successful before, not asked for again.
pub fn read(
    repo: &Path,
    project: &Project,
    recorded: &Deployments,
    current: &[u64],
    known: &[Deployment],
) -> Earlier {
    let hosting = project.hosting();
    collect(project, recorded, current, known, |rest| {
        forge::tool(&hosting, repo, &["api", rest])
    })
}

/// [`read`], with `api` answering `gh api <rest>`.
fn collect(
    project: &Project,
    recorded: &Deployments,
    current: &[u64],
    known: &[Deployment],
    mut api: impl FnMut(&str) -> Result<String, String>,
) -> Earlier {
    let mut out = Earlier::default();
    let mut reads = 0;
    for id in current {
        let Some(at) = recorded.deployments.iter().position(|d| d.id == *id) else {
            continue;
        };
        let (newer, older) = recorded.deployments.split_at(at + 1);
        let environment = &newer[at].environment;
        let older = older.iter().filter(|d| d.environment == *environment);
        if project.forge != Forge::GitHub {
            let succeeded = older.filter(|d| d.state() == DeployState::Success);
            out.deployments.extend(succeeded.take(MAX_EARLIER).cloned());
            continue;
        }
        for d in older.take(MAX_EARLIER) {
            if let Some(found) = known.iter().find(|k| k.id == d.id) {
                out.deployments.push(found.clone());
                continue;
            }
            if reads == MAX_STATUS_READS {
                out.partial = Some(format!(
                    "the statuses of only {MAX_STATUS_READS} earlier deployments were read"
                ));
                break;
            }
            reads += 1;
            let statuses = api(&format!(
                "repos/{}/deployments/{}/statuses?per_page=10",
                project.path, d.id
            ));
            match statuses.and_then(|text| succeeded(d, &text)) {
                Ok(found) => out.deployments.extend(found),
                // Most likely the next one fails too (rate limit, network): asked no more.
                Err(e) => {
                    out.partial = Some(format!("earlier deployments weren't all read: {e}"));
                    return out;
                }
            }
        }
    }
    out
}

/// `deployment` as its `success` status tells it, when it has one among `text`.
fn succeeded(deployment: &Deployment, text: &str) -> Result<Option<Deployment>, String> {
    let v = json(text)?;
    let list = v
        .as_array()
        .ok_or("unexpected answer from the forge: not a list")?;
    Ok(list
        .iter()
        .find(|s| github_state(at(s, "/state")) == DeployState::Success)
        .map(|status| {
            let mut found = deployment.clone();
            take_status(&mut found, status);
            found
        }))
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
