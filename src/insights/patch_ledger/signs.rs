//! What says that upstream may have a patch already: its commit, the same change under another
//! commit, a commit that names it, or that nothing is left of it when it is picked there. A
//! sign, not a verdict: upstream may have changed the same lines for another reason, or taken
//! the patch back since.

use std::path::Path;

use super::store::Entry;
use crate::git;
use crate::insights::cherry_plan::Brief;
use crate::insights::{Evidence, same_patch};

/// A shorter title ("Fix typo", "WIP") is one anybody may have used.
const MIN_TITLE: usize = 15;
/// So many commits are looked at that hold a title or a number searched for somewhere.
const MAX_NAMING: &str = "-n200";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sign {
    /// The commit itself is in upstream's history.
    Contains,
    /// This upstream commit makes the same change.
    Same(Brief),
    /// This upstream commit's message has the patch's hash in it.
    NamesCommit(Brief),
    /// This upstream commit is of the pull request written down for the patch.
    NamesRequest(Brief),
    /// This upstream commit has the same title.
    SameTitle(Brief),
    /// Picking it onto upstream changes nothing.
    NothingLeft,
    /// This upstream commit says that it reverts the one upstream has it by.
    TakenBack(Brief),
}

impl Sign {
    pub fn evidence(&self) -> Evidence {
        match self {
            Sign::Contains | Sign::Same(_) | Sign::NothingLeft => Evidence::Observed,
            _ => Evidence::Inferred,
        }
    }

    /// The upstream commit it is about.
    pub fn commit(&self) -> Option<&Brief> {
        match self {
            Sign::Same(c)
            | Sign::NamesCommit(c)
            | Sign::NamesRequest(c)
            | Sign::SameTitle(c)
            | Sign::TakenBack(c) => Some(c),
            Sign::Contains | Sign::NothingLeft => None,
        }
    }
}

/// Before each commit, and between its fields.
const RECORD: char = '\x1e';
const FIELD: char = '\x1f';

/// The commits `git log args` lists.
pub(super) fn log(repo: &Path, args: &[&str]) -> Result<Vec<Brief>, String> {
    let mut all = vec![
        "--literal-pathspecs",
        "log",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--format=%x1e%H%x1f%an%x1f%ct%x1f%s",
    ];
    all.extend(args);
    let out = git::run(Some(repo), &all)?;
    Ok(out
        .split(RECORD)
        .skip(1)
        .filter_map(|record| {
            let mut fields = record.trim_end_matches('\n').splitn(4, FIELD);
            Some(Brief {
                hash: fields.next()?.to_owned(),
                author: fields.next()?.to_owned(),
                time: fields.next()?.parse().unwrap_or(0),
                summary: fields.next()?.to_owned(),
            })
        })
        .collect())
}

/// The commit `rev`.
pub(super) fn brief(repo: &Path, rev: &str) -> Result<Brief, String> {
    log(repo, &["-1", rev, "--"])?
        .pop()
        .ok_or_else(|| crate::i18n::text("patch-ledger-error-commit").to_owned())
}

/// The latest commit since `since` on `tip` whose message says, as `git revert` writes it, that
/// it reverts `hash`; none when that was reverted in turn.
pub(super) fn reverted(
    repo: &Path,
    hash: &str,
    since: &str,
    tip: &str,
) -> Result<Option<Brief>, String> {
    let latest = |hash: &str, since: &str| -> Result<Option<Brief>, String> {
        let grep = format!("--grep=This reverts commit {hash}");
        let range = format!("{since}..{tip}");
        let args = ["--fixed-strings", "-n1", &grep, &range, "--"];
        Ok(log(repo, &args)?.pop())
    };
    let Some(revert) = latest(hash, since)? else {
        return Ok(None);
    };
    // Taken back and forth: every other one leaves it there.
    let (mut last, mut standing) = (revert.clone(), true);
    while let Some(next) = latest(&last.hash, &last.hash)? {
        (last, standing) = (next, !standing);
    }
    Ok(standing.then_some(revert))
}

/// The signs that `upstream` (a commit) has `patch`, the change of `entry`.
pub(super) fn of(
    repo: &Path,
    entry: &Entry,
    patch: &Brief,
    upstream: &str,
) -> Result<Vec<Sign>, String> {
    if git::is_ancestor(repo, &patch.hash, upstream) {
        let back = reverted(repo, &patch.hash, &patch.hash, upstream)?.map(Sign::TakenBack);
        return Ok([Sign::Contains].into_iter().chain(back).collect());
    }
    let mut signs = Vec::new();
    // The latest: an earlier one was reverted, or there would be nothing to change again.
    if let Some(same) = same_patch::find(repo, &patch.hash, upstream)?.first() {
        signs.push(Sign::Same(brief(repo, same)?));
        signs.extend(reverted(repo, same, same, upstream)?.map(Sign::TakenBack));
    }
    for named in named(repo, entry, patch, upstream)? {
        // Each commit is said once.
        let hash = |s: &Sign| s.commit().map(|c| c.hash.clone());
        if !signs.iter().any(|s| hash(s) == hash(&named)) {
            signs.push(named);
        }
    }
    Ok(signs)
}

/// The upstream commits since the patch whose message speaks of it: one of each kind, the
/// latest.
fn named(
    repo: &Path,
    entry: &Entry,
    patch: &Brief,
    upstream: &str,
) -> Result<impl Iterator<Item = Sign> + use<>, String> {
    let range = format!("{}..{upstream}", patch.hash);
    // Each searched for by itself: many commits with a common title don't hide the others.
    let find = |what: &str, is: &dyn Fn(&str) -> bool| -> Result<Option<Brief>, String> {
        let grep = format!("--grep={what}");
        let found = log(repo, &["--fixed-strings", MAX_NAMING, &grep, &range, "--"])?;
        Ok(found.into_iter().find(|c| is(&c.summary)))
    };
    let title = patch.summary.trim();
    let request = request_number(&entry.link).map(|n| format!("#{n}"));
    let by_hash = find(&patch.hash, &|_| true)?.map(Sign::NamesCommit);
    let by_request = match &request {
        Some(number) => find(number, &|s| is_of_request(s, number))?.map(Sign::NamesRequest),
        None => None,
    };
    let by_title = if title.chars().count() >= MIN_TITLE {
        find(bare(title), &|s| bare(s) == bare(title))?.map(Sign::SameTitle)
    } else {
        None
    };
    Ok([by_hash, by_request, by_title].into_iter().flatten())
}

/// A title without the `(#12)` that a squash merge adds.
fn bare(title: &str) -> &str {
    let title = title.trim();
    title
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" (#"))
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(title, |(s, _)| s)
}

/// Whether a commit titled `summary` merges pull request `request` (`#12`), as forges title it.
fn is_of_request(summary: &str, request: &str) -> bool {
    summary.trim_end().ends_with(&format!("({request})"))
        || summary
            .strip_prefix("Merge pull request ")
            .and_then(|s| s.split(' ').next())
            == Some(request)
}

/// The number of the pull request at `link`; an issue's isn't one, as what closes it may be
/// another change.
fn request_number(link: &str) -> Option<&str> {
    let after = ["/pull/", "/pulls/", "/merge_requests/", "/pull-requests/"]
        .iter()
        .find_map(|word| link.split_once(word))?
        .1;
    let end = after
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len());
    Some(&after[..end]).filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_requests_are_told_as_forges_write_them() {
        assert_eq!(bare("Keep the lock (#12)"), "Keep the lock");
        assert_eq!(bare("Keep the lock "), "Keep the lock");
        assert_eq!(bare("Keep the lock (again)"), "Keep the lock (again)");
        assert!(is_of_request("Keep the lock (#12)", "#12"));
        assert!(is_of_request("Merge pull request #12 from a/b", "#12"));
        assert!(!is_of_request("Merge pull request #123 from a/b", "#12"));
        assert!(!is_of_request("Follow up on #12", "#12"));
        assert_eq!(request_number("https://x.y/a/b/pull/12/files"), Some("12"));
        assert_eq!(
            request_number("https://x.y/a/-/merge_requests/3"),
            Some("3")
        );
        assert_eq!(request_number("https://x.y/a/b/issues/12"), None);
        assert_eq!(request_number("#12"), None);
    }
}
