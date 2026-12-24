//! Where a patch of the ledger is on the fork's branch: its commit, the commit it became, or
//! neither; and whether something there says that it was reverted.

use std::path::Path;

use super::signs;
use crate::insights::cherry_plan::Brief;
use crate::insights::{commits, same_patch};

/// Whether the fork's branch has the patch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    /// Its commit isn't in the repository (any more).
    #[default]
    Missing,
    /// The branch has the commit.
    On,
    /// The branch has the same change as this commit (it was rebased, amended in its message…).
    Rewritten(Brief),
    /// The branch has neither; `alike`: a commit of the fork's with the same title.
    Off { alike: Option<Brief> },
}

/// What was found of a patch in the repository.
#[derive(Clone, Debug, Default)]
pub(super) struct Located {
    /// Its commit, when it is there.
    pub patch: Option<Brief>,
    pub standing: Standing,
    pub reverted: Option<Brief>,
    pub error: Option<String>,
}

impl Located {
    /// The commit that is the patch on the fork's branch.
    pub(super) fn on_branch(&self) -> Option<&str> {
        match &self.standing {
            Standing::On => self.patch.as_ref().map(|c| c.hash.as_str()),
            Standing::Rewritten(now) => Some(&now.hash),
            Standing::Missing | Standing::Off { .. } => None,
        }
    }
}

/// Where the patch `commit` is on `branch`; `upstream` is upstream's tip, if it is known.
pub(super) fn locate(repo: &Path, commit: &str, branch: &str, upstream: Option<&str>) -> Located {
    let mut found = Located::default();
    let patch = commits::resolve(repo, commit).and_then(|hash| match hash {
        Some(hash) => signs::brief(repo, &hash).map(Some),
        None => Ok(None),
    });
    let patch = match patch {
        Ok(Some(patch)) => patch,
        Ok(None) => return found,
        // Not read is not gone.
        Err(e) => {
            found.standing = Standing::Off { alike: None };
            found.error = Some(e);
            return found;
        }
    };
    match standing(repo, &patch, branch, upstream) {
        Ok(standing) => found.standing = standing,
        Err(e) => {
            found.standing = Standing::Off { alike: None };
            found.error = Some(e);
        }
    }
    let recorded = patch.hash.clone();
    found.patch = Some(patch);
    // Rebased with the patch, a revert names the commit there was before.
    let names = found.on_branch().map(|now| [(now, now), (&recorded, now)]);
    let reverted = names
        .into_iter()
        .flatten()
        .map(|(name, now)| signs::reverted(repo, name, now, branch))
        .find(|found| !matches!(found, Ok(None)));
    match reverted {
        Some(Ok(reverted)) => found.reverted = reverted,
        Some(Err(e)) => found.error = Some(e),
        None => {}
    }
    found
}

fn standing(
    repo: &Path,
    patch: &Brief,
    branch: &str,
    upstream: Option<&str>,
) -> Result<Standing, String> {
    if commits::is_in(repo, &patch.hash, branch)? {
        return Ok(Standing::On);
    }
    // One upstream made as well is upstream's, not the fork's rewritten.
    let of_upstream = |hash: &str| match upstream {
        Some(tip) => commits::is_in(repo, hash, tip),
        None => Ok(false),
    };
    for same in same_patch::find(repo, &patch.hash, branch)? {
        if !of_upstream(&same)? {
            return Ok(Standing::Rewritten(signs::brief(repo, &same)?));
        }
    }
    let grep = format!("--grep={}", patch.summary);
    let range = format!("{}..{branch}", patch.hash);
    let titled = commits::log(repo, &["--fixed-strings", "-n50", &grep, &range, "--"])?;
    let mut alike = None;
    for commit in titled {
        if !commit.summary.is_empty()
            && commit.summary == patch.summary
            && !of_upstream(&commit.hash)?
        {
            alike = Some(commit);
            break;
        }
    }
    Ok(Standing::Off { alike })
}
