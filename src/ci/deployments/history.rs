//! The successful deployments of an environment before its current one. GitHub adds an
//! `inactive` status to a deployment another one replaces, and some tools add it to failed ones
//! too: a deployment counts here only when a `success` is among its statuses. GitLab keeps the
//! status each deployment ended with, so nothing more is asked of it.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::Value;

use super::{DeployState, Deployment, Deployments, MAX_DEPLOYMENTS, github_state, json};
use super::{take_status, time};
use crate::ci::Project;
use crate::forge::{self, Forge};
use crate::pull_request::at;

/// So many deployments before an environment's current one are looked at; those of the same
/// commit in a row count once.
const MAX_EARLIER: usize = 5;
/// So many deployments' statuses are read for all the environments together.
const MAX_STATUS_READS: usize = 20;
/// So many statuses of a deployment are read: the most GitHub answers at once.
const MAX_STATUSES: usize = 100;
/// A deployment that hasn't succeeded this long (seconds) after its latest status isn't asked
/// about again.
const SETTLED: i64 = 24 * 3600;

/// What an environment ran before its current deployment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    /// The current deployment's id.
    pub current: u64,
    /// The earlier successful ones, newest first, without a gap: where reading stopped, the
    /// older ones are left out.
    pub earlier: Vec<Deployment>,
    /// Other successful records of those commits, left out of `earlier`: when they finished
    /// tells what ran when.
    pub repeats: Vec<Deployment>,
    /// A record newer than the current one, of another commit, that was replaced: that commit
    /// may have run there just before.
    pub replaced: Option<Deployment>,
    /// Older ones may exist that weren't looked at.
    pub cut: bool,
    /// Why some that may matter are missing, when they are.
    pub why: Option<String>,
}

/// What earlier reads found that no longer changes, not asked for again.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    /// As their `success` status tells them, by id.
    succeeded: HashMap<u64, Deployment>,
    /// Ids of those that ended without one.
    unsuccessful: HashSet<u64>,
}

/// What ran before each of `current` (ids in `recorded`, the ones that matter most first).
pub fn read(
    repo: &Path,
    project: &Project,
    recorded: &Deployments,
    current: &[u64],
    memory: &mut Memory,
) -> Vec<Past> {
    let hosting = project.hosting();
    collect(project, recorded, current, memory, |rest| {
        forge::tool(&hosting, repo, &["api", rest])
    })
}

/// [`read`], with `api` answering `gh api <rest>`.
fn collect(
    project: &Project,
    recorded: &Deployments,
    current: &[u64],
    memory: &mut Memory,
    api: impl FnMut(&str) -> Result<String, String>,
) -> Vec<Past> {
    let listed: HashSet<u64> = recorded.deployments.iter().map(|d| d.id).collect();
    memory.succeeded.retain(|id, _| listed.contains(id));
    memory.unsuccessful.retain(|id| listed.contains(id));
    let mut reader = Reader {
        project,
        memory,
        api,
        reads: 0,
        stopped: None,
    };
    let list = &recorded.deployments;
    let past = |id: &u64| {
        let at = list.iter().position(|d| d.id == *id)?;
        let mut past = reader.before(&list[at], &list[at + 1..]);
        past.cut |= list.len() >= MAX_DEPLOYMENTS;
        let replaced = |d: &&Deployment| {
            let here = d.environment == list[at].environment && d.sha != list[at].sha;
            here && d.state() == DeployState::Inactive
        };
        past.replaced = list[..at].iter().rfind(replaced).cloned();
        Some(past)
    };
    current.iter().filter_map(past).collect()
}

/// Finds out which deployments succeeded, within the limits.
struct Reader<'a, F> {
    project: &'a Project,
    memory: &'a mut Memory,
    api: F,
    reads: usize,
    /// Why nothing more is asked: the limit is reached, or a read failed and most likely the
    /// next one would too (rate limit, network).
    stopped: Option<String>,
}

impl<F: FnMut(&str) -> Result<String, String>> Reader<'_, F> {
    /// What the environment of `current` ran, among the `older` records. A commit deployed
    /// several times in a row (one record for each job, a redeployment) is listed once, by its
    /// newest, and asked about once.
    fn before(&mut self, current: &Deployment, older: &[Deployment]) -> Past {
        let mut past = Past {
            current: current.id,
            ..Past::default()
        };
        let github = self.project.forge == Forge::GitHub;
        let mut looked_at = 0;
        let mine = |d: &&Deployment| d.environment == current.environment;
        for d in older.iter().filter(mine) {
            if !github && d.state() != DeployState::Success {
                continue;
            }
            if d.sha == past.earlier.last().unwrap_or(current).sha {
                let known = self.memory.succeeded.get(&d.id);
                past.repeats
                    .extend(if github { known } else { Some(d) }.cloned());
                continue;
            }
            if looked_at == MAX_EARLIER {
                past.cut = true;
                if past.earlier.len() < MAX_EARLIER {
                    past.why = Some(format!(
                        "only {MAX_EARLIER} deployments before the current one were looked at"
                    ));
                }
                break;
            }
            looked_at += 1;
            if !github {
                past.earlier.push(d.clone());
                continue;
            }
            // Where reading stops, this environment's older ones are left out; what is known
            // of the next environments is still theirs.
            match self.succeeded(d) {
                Ok(Some(success)) => past.earlier.push(success),
                Ok(None) => {}
                Err(why) => {
                    past.cut = true;
                    past.why = Some(why);
                    break;
                }
            }
        }
        past
    }

    /// GitHub's deployment `d` as its success tells it, `None` when it had none, or why it
    /// can't be told.
    fn succeeded(&mut self, d: &Deployment) -> Result<Option<Deployment>, String> {
        if let Some(known) = self.memory.succeeded.get(&d.id) {
            return Ok(Some(known.clone()));
        }
        if self.memory.unsuccessful.contains(&d.id) {
            return Ok(None);
        }
        if self.stopped.is_none() && self.reads == MAX_STATUS_READS {
            self.stopped = Some(format!(
                "the statuses of only {MAX_STATUS_READS} earlier deployments were read"
            ));
        }
        if let Some(why) = &self.stopped {
            return Err(why.clone());
        }
        self.reads += 1;
        let statuses = (self.api)(&format!(
            "repos/{}/deployments/{}/statuses?per_page={MAX_STATUSES}",
            self.project.path, d.id
        ));
        let list = statuses.and_then(|text| match json(&text)? {
            Value::Array(list) => Ok(list),
            _ => Err("unexpected answer from the forge: not a list".to_owned()),
        });
        let list = list.map_err(|e| {
            let why = format!("earlier deployments weren't all read: {e}");
            self.stopped = Some(why.clone());
            why
        })?;
        let success = |s: &&Value| github_state(at(s, "/state")) == DeployState::Success;
        if let Some(status) = list.iter().find(success) {
            let mut found = d.clone();
            take_status(&mut found, status);
            self.memory.succeeded.insert(d.id, found.clone());
            return Ok(Some(found));
        }
        if list.len() >= MAX_STATUSES {
            return Err(format!(
                "only the latest {MAX_STATUSES} statuses of a deployment were read"
            ));
        }
        let latest = list.first().and_then(|s| time(at(s, "/created_at")));
        let settled = |at| crate::git::now() - at > SETTLED;
        if latest.or(d.created).is_some_and(settled) {
            self.memory.unsuccessful.insert(d.id);
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
