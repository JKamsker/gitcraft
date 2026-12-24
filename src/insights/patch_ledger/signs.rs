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
/// So many commits are looked at that hold what is searched for somewhere.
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
            Sign::Same(c) | Sign::NamesCommit(c) | Sign::NamesRequest(c) | Sign::SameTitle(c) => {
                Some(c)
            }
            Sign::Contains | Sign::NothingLeft => None,
        }
    }
}

/// Before each commit, and between its fields.
const RECORD: char = '\x1e';
const FIELD: char = '\x1f';

/// The commits `git log args` lists, each with its whole message.
pub(super) fn log(repo: &Path, args: &[&str]) -> Result<Vec<(Brief, String)>, String> {
    let mut all = vec![
        "log",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--format=%x1e%H%x1f%an%x1f%ct%x1f%s%x1f%B",
    ];
    all.extend(args);
    let out = git::run(Some(repo), &all)?;
    Ok(out
        .split(RECORD)
        .skip(1)
        .filter_map(|record| {
            let mut fields = record.splitn(5, FIELD);
            let brief = Brief {
                hash: fields.next()?.to_owned(),
                author: fields.next()?.to_owned(),
                time: fields.next()?.parse().unwrap_or(0),
                summary: fields.next()?.to_owned(),
            };
            Some((brief, fields.next()?.to_owned()))
        })
        .collect())
}

/// The commit `rev`.
pub(super) fn brief(repo: &Path, rev: &str) -> Result<Brief, String> {
    log(repo, &["-1", rev, "--"])?
        .pop()
        .map(|(brief, _)| brief)
        .ok_or_else(|| crate::i18n::text("patch-ledger-error-commit").to_owned())
}

/// The signs that `upstream` (a commit) has `patch`, the change of `entry`.
pub(super) fn of(
    repo: &Path,
    entry: &Entry,
    patch: &Brief,
    upstream: &str,
) -> Result<Vec<Sign>, String> {
    if git::is_ancestor(repo, &patch.hash, upstream) {
        return Ok(vec![Sign::Contains]);
    }
    let mut signs = Vec::new();
    // The oldest: later ones made it again (after a revert).
    if let Some(same) = same_patch::find(repo, &patch.hash, upstream)?.last() {
        signs.push(Sign::Same(brief(repo, same)?));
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
    let title = patch.summary.trim();
    let title = (title.chars().count() >= MIN_TITLE).then_some(title);
    let request = request_number(&entry.link).map(|n| format!("#{n}"));
    let hash = &patch.hash;
    let mut greps = vec![format!("--grep={hash}")];
    greps.extend(title.map(|t| format!("--grep={t}")));
    greps.extend(request.as_ref().map(|r| format!("--grep={r}")));
    let range = format!("{hash}..{upstream}");
    let mut args = vec!["--fixed-strings", MAX_NAMING];
    args.extend(greps.iter().map(String::as_str));
    args.extend([range.as_str(), "--"]);
    let (mut by_hash, mut by_request, mut by_title) = (None, None, None);
    for (commit, message) in log(repo, &args)? {
        let of_request = request
            .as_deref()
            .is_some_and(|r| is_of_request(&commit.summary, r));
        if message.contains(hash.as_str()) {
            by_hash.get_or_insert(Sign::NamesCommit(commit));
        } else if of_request {
            by_request.get_or_insert(Sign::NamesRequest(commit));
        } else if title.is_some_and(|t| same_title(&commit.summary, t)) {
            by_title.get_or_insert(Sign::SameTitle(commit));
        }
    }
    Ok([by_hash, by_request, by_title].into_iter().flatten())
}

/// `title`, with the `(#12)` a squash merge adds or without.
fn same_title(summary: &str, title: &str) -> bool {
    let bare = |s: &str| -> String {
        let s = s.trim();
        s.strip_suffix(')')
            .and_then(|s| s.rsplit_once(" (#"))
            .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .map_or(s, |(s, _)| s)
            .to_owned()
    };
    bare(summary) == bare(title)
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
        assert!(same_title("Keep the lock (#12)", "Keep the lock"));
        assert!(same_title("Keep the lock", "Keep the lock (#4)"));
        assert!(!same_title("Keep the lock (again)", "Keep the lock"));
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
