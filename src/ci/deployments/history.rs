//! The successful deployments of an environment before its current one. GitHub adds an
//! `inactive` status to a deployment another one replaces, and some tools add it to failed ones
//! too: a deployment counts here only when a `success` is among its statuses. GitLab keeps the
//! status each deployment ended with, so nothing more is asked of it.

use std::path::Path;

use serde_json::Value;

use super::{DeployState, Deployment, Deployments, github_state, json, take_status};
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

/// The earlier successful deployments found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Earlier {
    /// Newest first within an environment, without a gap: where reading stopped, the older
    /// ones of that environment are left out.
    pub deployments: Vec<Deployment>,
    /// Why some are missing, when they are.
    pub partial: Vec<String>,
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
    api: impl FnMut(&str) -> Result<String, String>,
) -> Earlier {
    let mut reader = Reader {
        project,
        known,
        api,
        reads: 0,
        stopped: false,
        partial: Vec::new(),
    };
    let mut deployments = Vec::new();
    for id in current {
        if let Some(at) = recorded.deployments.iter().position(|d| d.id == *id) {
            let (newer, older) = recorded.deployments.split_at(at + 1);
            deployments.extend(reader.before(&newer[at], older));
        }
    }
    Earlier {
        deployments,
        partial: reader.partial,
    }
}

/// Finds out which deployments succeeded, within the limits.
struct Reader<'a, F> {
    project: &'a Project,
    known: &'a [Deployment],
    api: F,
    reads: usize,
    /// Nothing more is asked: the limit is reached, or a read failed and most likely the next
    /// one would too (rate limit, network).
    stopped: bool,
    partial: Vec<String>,
}

impl<F: FnMut(&str) -> Result<String, String>> Reader<'_, F> {
    /// The successful deployments among `older` to the environment of `current`. A commit
    /// deployed several times in a row (one record for each job, a redeployment) is listed
    /// once, by its newest, and asked about once.
    fn before(&mut self, current: &Deployment, older: &[Deployment]) -> Vec<Deployment> {
        let environment = &current.environment;
        let mut found: Vec<Deployment> = Vec::new();
        let mut looked_at = 0;
        for d in older.iter().filter(|d| d.environment == *environment) {
            let github = self.project.forge == Forge::GitHub;
            if d.sha == found.last().unwrap_or(current).sha
                || (!github && d.state() != DeployState::Success)
            {
                continue;
            }
            if looked_at == MAX_EARLIER {
                if found.len() < MAX_EARLIER {
                    self.partial.push(format!(
                        "only {MAX_EARLIER} deployments to {environment} before its \
                             current one were looked at"
                    ));
                }
                break;
            }
            looked_at += 1;
            if !github {
                found.push(d.clone());
                continue;
            }
            // Where reading stops, this environment's older ones are left out; what is known
            // of the next environments is still theirs.
            match self.outcome(d) {
                Outcome::Succeeded(success) => found.push(*success),
                Outcome::Not => {}
                Outcome::Unknown => break,
            }
        }
        found
    }

    /// How GitHub's deployment `d` ended.
    fn outcome(&mut self, d: &Deployment) -> Outcome {
        if let Some(known) = self.known.iter().find(|k| k.id == d.id) {
            return Outcome::Succeeded(Box::new(known.clone()));
        }
        if self.stopped {
            return Outcome::Unknown;
        }
        if self.reads == MAX_STATUS_READS {
            self.stopped = true;
            self.partial.push(format!(
                "the statuses of only {MAX_STATUS_READS} earlier deployments were read"
            ));
            return Outcome::Unknown;
        }
        self.reads += 1;
        let statuses = (self.api)(&format!(
            "repos/{}/deployments/{}/statuses?per_page={MAX_STATUSES}",
            self.project.path, d.id
        ));
        match statuses.and_then(|text| succeeded(d, &text)) {
            Ok(outcome) => {
                if matches!(outcome, Outcome::Unknown) {
                    self.partial.push(format!(
                        "only the latest {MAX_STATUSES} statuses of a deployment to {} were read",
                        d.environment
                    ));
                }
                outcome
            }
            Err(e) => {
                self.stopped = true;
                let why = format!("earlier deployments weren't all read: {e}");
                self.partial.push(why);
                Outcome::Unknown
            }
        }
    }
}

/// How a deployment ended, by all its statuses.
enum Outcome {
    /// As its `success` status tells it.
    Succeeded(Box<Deployment>),
    Not,
    /// It wasn't asked, or not all its statuses were read.
    Unknown,
}

/// How `deployment` ended, by its statuses `text`.
fn succeeded(deployment: &Deployment, text: &str) -> Result<Outcome, String> {
    let v = json(text)?;
    let list = v
        .as_array()
        .ok_or("unexpected answer from the forge: not a list")?;
    let success = |s: &&Value| github_state(at(s, "/state")) == DeployState::Success;
    Ok(match list.iter().find(success) {
        Some(status) => {
            let mut found = Box::new(deployment.clone());
            take_status(&mut found, status);
            Outcome::Succeeded(found)
        }
        None if list.len() >= MAX_STATUSES => Outcome::Unknown,
        None => Outcome::Not,
    })
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
