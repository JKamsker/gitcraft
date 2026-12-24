//! What a commit may need along when it is cherry-picked onto another branch (issue #173 item
//! 14): the commits between the two that wrote the lines it changes, created a file it changes
//! or introduced a name it uses, each with that evidence, and those commits' own.
//!
//! These are suggestions, not proven dependencies: a line written by a commit doesn't make the
//! commit needed, and a need that shows in neither lines nor names (a changed signature, a
//! setting, a behaviour) isn't found. So nothing is picked on its own: the user chooses, and
//! [`rehearse`] plays the choice in a scratch worktree.

mod clues;
mod read;
pub mod rehearse;
mod symbols;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use super::{Provenance, same_patch};
use crate::git;

/// How much is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The latest so many commits before the one picked are looked at.
    pub max_commits: usize,
    /// No more commits are read once they change so many lines.
    pub max_lines: usize,
    /// A file changed by more lines than this in a commit isn't read for names.
    pub max_file_lines: u32,
    /// At most so many suggested commits are asked what they need in turn.
    pub max_followed: usize,
    /// The files of a commit whose lines are traced.
    pub max_files: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_commits: 500,
            max_lines: 300_000,
            max_file_lines: 3000,
            max_followed: 25,
            max_files: 60,
        }
    }
}

/// Why a commit may be needed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clue {
    /// It created (or renamed) a file that is changed, and that the target doesn't have.
    File { path: String },
    /// It introduced a name that is used, and that is nowhere on the target.
    Symbol {
        name: String,
        /// Where it is used, in the commit that needs it.
        used: (String, u32),
        /// Where it is defined, in the commit that introduced it.
        defined: (String, u32),
    },
    /// It wrote lines that are changed.
    Lines(Written),
    /// It wrote lines right beside those changed: Git may see a conflict there.
    Beside(Written),
}

/// Lines of a file that a commit wrote.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Written {
    /// The file and its lines (first to last), as they are just before the change that needs
    /// them.
    pub path: String,
    pub lines: Vec<(u32, u32)>,
    /// The file's name in the commit that wrote them.
    pub then: String,
}

impl Clue {
    /// Read from Git, or worked out from how names are spelled.
    pub fn evidence(&self) -> super::Evidence {
        match self {
            Clue::Symbol { .. } => super::Evidence::Inferred,
            _ => super::Evidence::Observed,
        }
    }

    /// Whether what it speaks for is worth following: neighbouring lines alone aren't.
    fn strong(&self) -> bool {
        !matches!(self, Clue::Beside(_))
    }
}

/// A commit, as it is listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brief {
    pub hash: String,
    pub summary: String,
    pub author: String,
    pub time: i64,
}

/// A commit in between, and why it may be needed: each clue with the commit that needs it (the
/// one picked, or another suggested one). Without a clue, nothing says that it is needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Earlier {
    pub commit: Brief,
    pub clues: Vec<(String, Clue)>,
}

impl Earlier {
    pub fn suggested(&self) -> bool {
        !self.clues.is_empty()
    }

    /// Whether only neighbouring lines speak for it.
    pub fn weak(&self) -> bool {
        !self.clues.iter().any(|(_, c)| c.strong())
    }
}

/// Whether the target has the commit already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    /// It is in the target's history.
    Itself,
    /// The target has this commit, which makes the same change.
    As(String),
}

/// What reading less than everything left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gap {
    /// Only the latest commits were read.
    Commits(usize),
    /// Large changes weren't read for names.
    LargeFiles(usize),
    /// Lines of so many files weren't traced.
    Untraced(usize),
    /// Not every suggested commit was asked what it needs itself.
    Unfollowed(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub commit: Brief,
    /// The branch or commit picked onto, as it was named, and where it was.
    pub target: String,
    pub target_tip: String,
    pub landed: Option<Landed>,
    /// The commits in between, oldest first: the order to pick them in.
    pub earlier: Vec<Earlier>,
    /// Commits in between that the target has already under another hash.
    pub already: usize,
    pub gaps: Vec<Gap>,
    pub provenance: Provenance,
}

/// A commit in between, with what it changes.
struct Change {
    commit: Brief,
    names: symbols::Names,
}

/// The name of the picked commit in the provenance: it is selected, not a ref.
pub const PICKED: &str = "picked commit";

/// What cherry-picking `commit` onto `target` may need along. Reads only.
pub fn plan(repo: &Path, commit: &str, target: &str, limits: &Limits) -> Result<Plan, String> {
    let picked = git::resolve(repo, commit)?;
    let target_tip = git::resolve(repo, target)?;
    let subject = read::commit(repo, &picked, limits)?;
    let shown = git::short_ref(target);
    let provenance = Provenance::new(
        "git log, git blame, git grep",
        format!("{shown}..{}", picked.get(..8).unwrap_or(&picked)),
    )
    .tip(shown, &target_tip)
    .tip(PICKED, &picked);
    let mut plan = Plan {
        commit: subject.commit.clone(),
        target: target.to_owned(),
        target_tip: target_tip.clone(),
        landed: None,
        earlier: Vec::new(),
        already: 0,
        gaps: Vec::new(),
        provenance,
    };
    if git::is_ancestor(repo, &picked, &target_tip) {
        plan.landed = Some(Landed::Itself);
        return Ok(plan);
    }
    plan.landed = same_patch::find(repo, &picked, &target_tip)?
        .into_iter()
        .next()
        .map(Landed::As);
    let between = read::between(repo, &picked, &target_tip, limits)?;
    plan.already = between.already;
    plan.gaps = between.gaps;
    let mut found = follow(
        repo,
        &subject,
        &between.changes,
        &target_tip,
        limits,
        &mut plan.gaps,
    )?;
    plan.earlier = between
        .changes
        .into_iter()
        .enumerate()
        .map(|(i, change)| Earlier {
            commit: change.commit,
            clues: found.remove(&i).unwrap_or_default(),
        })
        .collect();
    plan.gaps.sort();
    Ok(plan)
}

type Found = BTreeMap<usize, Vec<(String, Clue)>>;

/// The clues for each of `changes` (oldest first): what `subject` needs, then what those need.
fn follow(
    repo: &Path,
    subject: &Change,
    changes: &[Change],
    target: &str,
    limits: &Limits,
    gaps: &mut Vec<Gap>,
) -> Result<Found, String> {
    let mut found = Found::new();
    if changes.is_empty() {
        return Ok(found);
    }
    let mut asked = vec![false; changes.len()];
    let mut untraced = 0;
    // The one picked comes after them all; then the latest first, whose needs come before it.
    let mut next = Some((subject, changes.len()));
    let mut followed = 0;
    while let Some((needing, before)) = next {
        let earlier = &changes[..before];
        let (clues, missed) = clues::of(repo, needing, earlier, target, limits)?;
        untraced += missed;
        for (i, clue) in clues {
            let entry: &mut Vec<_> = found.entry(i).or_default();
            entry.push((needing.commit.hash.clone(), clue));
        }
        let open = |(i, clues): &(&usize, &Vec<(String, Clue)>)| {
            !asked[**i] && clues.iter().any(|(_, c)| c.strong())
        };
        let left = found.iter().filter(open).count();
        next = found
            .iter()
            .rev()
            .find(open)
            .map(|(i, _)| (&changes[*i], *i));
        if left > 0 && followed == limits.max_followed {
            gaps.push(Gap::Unfollowed(left));
            break;
        }
        followed += 1;
        if let Some((_, i)) = next {
            asked[i] = true;
        }
    }
    if untraced > 0 {
        gaps.push(Gap::Untraced(untraced));
    }
    Ok(found)
}
