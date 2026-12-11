//! Which branch a new worktree checks out: a local one not checked out anywhere, or a
//! remote-tracking one, checked out as a new local branch tracking it.

use crate::git::{Branch, Refs, Remote, Worktree};
use crate::repo::commands::local_name_of;

/// The branches a worktree could check out, and the ones checked out already.
#[derive(Default)]
pub(in crate::repo) struct Branches<'a> {
    local: &'a [Branch],
    /// Remote-tracking branches, as `origin/feature`.
    remote: Vec<&'a str>,
    /// The configured remotes, to tell `origin/feature`'s branch on its remote.
    remote_names: Vec<&'a str>,
    /// Local branches checked out in a worktree (this one too).
    busy: Vec<&'a str>,
}

/// What adding a worktree on a typed branch name does.
#[derive(Debug, PartialEq)]
pub(super) enum Checkout {
    /// Checks out this local branch.
    Local(String),
    /// Creates the local branch `local`, tracking the remote-tracking `remote` (`origin/x`).
    Track { local: String, remote: String },
    /// This local branch is checked out in a worktree already.
    Busy(String),
    /// No such branch.
    Unknown,
}

/// A branch to pick, as it is typed; `remote` for a remote-tracking one.
#[derive(Debug, PartialEq)]
pub(super) struct Choice<'a> {
    pub(super) name: &'a str,
    pub(super) remote: bool,
}

impl<'a> Branches<'a> {
    pub(in crate::repo) fn new(
        refs: &'a Refs,
        worktrees: &'a [Worktree],
        remotes: &'a [Remote],
    ) -> Self {
        Self {
            local: &refs.local,
            remote: refs
                .remotes
                .iter()
                .flat_map(|(_, list)| list.iter().map(|b| b.name.as_str()))
                .collect(),
            remote_names: remotes.iter().map(|r| r.name.as_str()).collect(),
            busy: worktrees
                .iter()
                .filter_map(|w| w.branch.as_deref())
                .collect(),
        }
    }

    fn is_local(&self, name: &str) -> bool {
        self.local.iter().any(|b| b.name == name)
    }

    /// What a worktree on `name` checks out: a remote-tracking branch with a local branch of
    /// its name is that local branch, as checking it out here would be.
    pub(super) fn resolve(&self, name: &str) -> Checkout {
        let name = name.trim();
        let local = if self.is_local(name) {
            name.to_owned()
        } else if self.remote.contains(&name) {
            let local = local_name_of(name, &self.remote_names);
            if !self.is_local(&local) {
                return Checkout::Track {
                    local,
                    remote: name.to_owned(),
                };
            }
            local
        } else {
            return Checkout::Unknown;
        };
        if self.busy.contains(&local.as_str()) {
            Checkout::Busy(local)
        } else {
            Checkout::Local(local)
        }
    }

    /// The local branch a worktree on `name` is on, to name its folder after.
    pub(super) fn local_name(&self, name: &str) -> String {
        match self.resolve(name) {
            Checkout::Local(n) | Checkout::Busy(n) | Checkout::Track { local: n, .. } => n,
            Checkout::Unknown => name.trim().to_owned(),
        }
    }

    /// The branches to pick from: local ones checked out nowhere, then remote-tracking ones
    /// with no local branch of their name (that one is listed, or checked out already).
    pub(super) fn choices(&self) -> Vec<Choice<'a>> {
        let local = self
            .local
            .iter()
            .map(|b| b.name.as_str())
            .filter(|n| !self.busy.contains(n))
            .map(|name| Choice {
                name,
                remote: false,
            });
        let remote = self
            .remote
            .iter()
            .copied()
            .filter(|n| !self.is_local(&local_name_of(n, &self.remote_names)))
            .map(|name| Choice { name, remote: true });
        local.chain(remote).collect()
    }
}

/// The choices matching `query`, best first: names starting with it, then ones with a part
/// (after a `/`) starting with it, then ones containing it, case aside. All of them for an
/// empty query, or one naming a choice exactly (to pick another).
pub(super) fn matches<'c, 'a>(choices: &'c [Choice<'a>], query: &str) -> Vec<&'c Choice<'a>> {
    let query = query.trim();
    if query.is_empty() || choices.iter().any(|c| c.name == query) {
        return choices.iter().collect();
    }
    let query = query.to_lowercase();
    let rank = |name: &str| {
        let name = name.to_lowercase();
        if name.starts_with(&query) {
            Some(0)
        } else if name.split('/').any(|part| part.starts_with(&query)) {
            Some(1)
        } else if name.contains(&query) {
            Some(2)
        } else {
            None
        }
    };
    let mut ranked: Vec<(u8, &Choice)> = choices
        .iter()
        .filter_map(|c| rank(c.name).map(|r| (r, c)))
        .collect();
    ranked.sort_by_key(|(r, _)| *r);
    ranked.into_iter().map(|(_, c)| c).collect()
}

#[cfg(test)]
#[path = "worktree_branch_tests.rs"]
mod tests;
