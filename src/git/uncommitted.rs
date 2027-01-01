//! Uncommitted changes as commits, for programs that are told of two commits to compare: the
//! tree of what is staged, or of the files as they are, made a commit that is on no branch and
//! that nothing refers to, until `git gc` prunes it.

use std::path::Path;

use super::{NO_SIGNATURE, run, run_env};

/// What `git blame` calls lines that aren't committed.
const AUTHOR: &str = "Not Committed Yet";
const EMAIL: &str = "not.committed.yet";
/// Its whole message.
const SUBJECT: &str = "gitcraft: uncommitted changes, as they were analyzed";

/// The commit of `tree` on `parent` (none before the first commit). The same tree on the same
/// parent is the same commit, whenever it is made.
pub(crate) fn commit(repo: &Path, tree: &str, parent: Option<&str>) -> Result<String, String> {
    let mut args = vec!["commit-tree", "--no-gpg-sign", "-m", SUBJECT];
    let mut date = "@0 +0000".to_owned();
    if let Some(parent) = parent {
        args.extend(["-p", parent]);
        let show = ["show", "-s", NO_SIGNATURE, "--format=%ct", parent, "--"];
        date = format!("@{} +0000", run(Some(repo), &show)?.trim());
    }
    args.push(tree);
    let env = [
        ("GIT_AUTHOR_NAME", AUTHOR),
        ("GIT_AUTHOR_EMAIL", EMAIL),
        ("GIT_AUTHOR_DATE", date.as_str()),
        ("GIT_COMMITTER_NAME", AUTHOR),
        ("GIT_COMMITTER_EMAIL", EMAIL),
        ("GIT_COMMITTER_DATE", date.as_str()),
    ];
    Ok(run_env(Some(repo), &args, &env)?.trim().to_owned())
}

/// Whether the commit by `author` about `summary` is one of [`commit`]'s: nobody lost it.
pub(super) fn is_one(author: &str, summary: &str) -> bool {
    author == AUTHOR && summary == SUBJECT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{Cancel, fixture::Repo, lost_commits};

    #[test]
    fn the_same_changes_are_the_same_commit_which_is_never_called_lost() -> Result<(), String> {
        let repo = Repo::new("uncommitted-commit")?;
        let one = repo.commit("one", &[("a", Some("1\n"))])?;
        let two = repo.commit("two", &[("a", Some("2\n"))])?;
        let tree = format!("{one}^{{tree}}");
        let tree = repo.git(&["rev-parse", &tree])?.trim().to_owned();
        let made = commit(repo.path(), &tree, Some(&two))?;
        assert_eq!(made, commit(repo.path(), &tree, Some(&two))?);
        assert_eq!(repo.git(&["show", &format!("{made}:a")])?, "1\n");
        assert_eq!(repo.git(&["rev-parse", &format!("{made}^")])?.trim(), two);
        // On no branch, and before any commit.
        assert!(repo.git(&["for-each-ref", "--contains", &made])?.is_empty());
        let root = commit(repo.path(), &tree, None)?;
        assert_ne!(root, made);
        // What the user lost is found, these aren't.
        repo.git(&["reset", "-q", "--hard", &one])?;
        let lost = lost_commits(repo.path(), &Cancel::default())?;
        let lost: Vec<_> = lost.into_iter().map(|c| c.hash).collect();
        assert_eq!(lost, [two]);
        Ok(())
    }
}
