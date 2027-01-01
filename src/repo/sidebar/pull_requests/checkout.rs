//! Checking out a pull request of the list: fetched first, when what it proposes never came to
//! this clone. The list is the forge's, so it names branches pushed since the last fetch, those
//! of forks, and ones that a clone made with a depth leaves out.

use std::path::Path;

use crate::forge::{Forge, PullRequest};
use crate::git;
use crate::repo::detached::Leave;
use crate::repo::operations::OperationPlan;
use crate::repo::{OpKind, Refresh, RepoTab};

/// What of a pull request isn't here yet, and the remote it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Missing {
    /// A branch of the repository itself.
    Branch { remote: String, name: String },
    /// A fork's latest commit, reached by the ref the forge keeps for the pull request.
    Commit {
        remote: String,
        pull: String,
        commit: String,
    },
}

impl RepoTab {
    /// Checks pull request `number` of the list out, after fetching what of it isn't here.
    pub(in crate::repo) fn checkout_pr(&mut self, number: u64, ctx: &egui::Context) {
        let Some(pr) = self.prs.iter().find(|pr| pr.number == number).cloned() else {
            return;
        };
        let Some(leave) = self.pr_checkout(&pr) else {
            return;
        };
        let Some(missing) = self.pr_missing(&pr, &leave) else {
            self.apply(leave.action(), ctx);
            return;
        };
        let path = self.path.clone();
        self.forge_then(
            ctx,
            move || Ok::<_, String>(missing.fetch(&path, leave)),
            move |tab, fetch, ctx| {
                if let Ok((steps, leave)) = fetch {
                    let label = format!("Fetch #{number}");
                    tab.leave_after(&label, leave);
                    tab.run_ops(&label, steps, Refresh::All, OpKind::plain(), ctx);
                }
            },
        );
    }

    /// How `pr` is checked out. A contributor's branch name is never a local or base-repository
    /// checkout target.
    pub(super) fn pr_checkout(&self, pr: &PullRequest) -> Option<Leave> {
        if pr.from_fork {
            return crate::pull_request::is_oid(&pr.sha).then(|| Leave::Checkout(pr.sha.clone()));
        }
        if self.refs.local.iter().any(|b| b.name == pr.branch) {
            return Some(Leave::Checkout(pr.branch.clone()));
        }
        if let Some(branch) = self
            .pr_remote_branch(pr)
            .filter(|b| pr.sha.is_empty() || b.target == pr.sha)
        {
            return Some(Leave::CheckoutRemote(branch.name.clone()));
        }
        let remote = self.pr_remote()?;
        Some(Leave::CheckoutRemote(format!("{remote}/{}", pr.branch)))
    }

    /// The remote the pull requests are of.
    fn pr_remote(&self) -> Option<String> {
        self.primary_forge_remote().map(str::to_owned).or_else(|| {
            self.hosting
                .is_none()
                .then(|| self.default_remote())
                .flatten()
        })
    }

    /// What has to be fetched before `pr` can be checked out as `leave` says, if anything.
    fn pr_missing(&self, pr: &PullRequest, leave: &Leave) -> Option<Missing> {
        let remote = self.pr_remote()?;
        match leave {
            Leave::CheckoutRemote(name) => {
                let here = self
                    .pr_remote_branch(pr)
                    .is_some_and(|b| b.name == *name && (pr.sha.is_empty() || b.target == pr.sha));
                let name = pr.branch.clone();
                (!here && super::plain_branch_name(&name))
                    .then_some(Missing::Branch { remote, name })
            }
            // One that isn't in the history shown may still be here: fetching it is then quick.
            Leave::Checkout(commit)
                if pr.from_fork && !self.commits.iter().any(|c| c.hash == *commit) =>
            {
                let pull = match self.forge()? {
                    Forge::GitLab => format!("refs/merge-requests/{}/head", pr.number),
                    Forge::GitHub | Forge::Forgejo | Forge::Gitea => {
                        format!("refs/pull/{}/head", pr.number)
                    }
                    // They have no such ref for what a fork proposes.
                    Forge::Azure | Forge::Bitbucket => return None,
                };
                Some(Missing::Commit {
                    remote,
                    pull,
                    commit: commit.clone(),
                })
            }
            _ => None,
        }
    }
}

impl Missing {
    /// The steps that bring it here, and what is checked out then.
    fn fetch(&self, repo: &Path, leave: Leave) -> (Vec<Vec<String>>, Leave) {
        let plan = OperationPlan::default();
        match self {
            // The very commit too: the branch may have moved on since the list was read.
            Self::Commit {
                remote,
                pull,
                commit,
            } => {
                let fetch = ["fetch", "--no-tags", "--", remote, pull, commit];
                (plan.git(&fetch).encode(), leave)
            }
            Self::Branch { remote, name } => {
                let tracking = format!("refs/remotes/{remote}/{name}");
                if follows(repo, remote, name) {
                    let branch = format!("+refs/heads/{name}:{tracking}");
                    let fetch = ["fetch", "--no-tags", "--", remote, &branch];
                    return (plan.git(&fetch).encode(), leave);
                }
                // A clone made with a depth follows its one branch, and git tracks no other. Told
                // to follow this one too, every later fetch would fail once it was deleted.
                let branch = format!("refs/heads/{name}:refs/heads/{name}");
                let steps = plan
                    .git(&["fetch", "--no-tags", "--", remote, &branch])
                    .git(&["config", &format!("branch.{name}.remote"), remote])
                    .git(&[
                        "config",
                        &format!("branch.{name}.merge"),
                        &format!("refs/heads/{name}"),
                    ]);
                (steps.encode(), Leave::Checkout(name.clone()))
            }
        }
    }
}

/// Whether a plain fetch from `remote` brings its branch `name` along.
fn follows(repo: &Path, remote: &str, name: &str) -> bool {
    let key = format!("remote.{remote}.fetch");
    let specs = git::run_ok_codes(Some(repo), &["config", "--get-all", &key], &[0, 1]);
    // Unread: as in most clones.
    specs.map_or(true, |specs| specs.lines().any(|spec| covers(spec, name)))
}

/// Whether the refspec `spec` fetches the branch `name`.
fn covers(spec: &str, name: &str) -> bool {
    let from = spec.trim().trim_start_matches('+');
    let from = from.split_once(':').map_or(from, |(from, _)| from);
    let branch = format!("refs/heads/{name}");
    match from.split_once('*') {
        Some((before, after)) => {
            branch.len() >= before.len() + after.len()
                && branch.starts_with(before)
                && branch.ends_with(after)
        }
        None => from == branch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_s_refspecs_say_which_branches_it_brings() {
        for (spec, name, brought) in [
            ("+refs/heads/*:refs/remotes/origin/*", "feature/x", true),
            ("refs/heads/*", "main", true),
            ("+refs/heads/main:refs/remotes/origin/main", "main", true),
            ("+refs/heads/main:refs/remotes/origin/main", "main2", false),
            ("+refs/heads/fix/*:refs/remotes/origin/fix/*", "fix", false),
            ("+refs/heads/fix/*:refs/remotes/origin/fix/*", "fix/a", true),
            ("+refs/tags/*:refs/tags/*", "main", false),
        ] {
            assert_eq!(covers(spec, name), brought, "{spec} {name}");
        }
    }
}
