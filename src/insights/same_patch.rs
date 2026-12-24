//! Finding a commit's change again on another branch, whatever its commit is called there: the
//! patch-ids `git rev-list --cherry-mark` compares, over the files the commit touches. Reads
//! only.

use std::path::Path;

use crate::git;

/// With more files than this the whole history is compared rather than that of the files (the
/// command line stays short).
const MAX_PATHS: usize = 200;

/// The files `commit` changes against its first parent (a rename as a removal and an addition).
pub(super) fn files_of(repo: &Path, commit: &str) -> Result<Vec<String>, String> {
    let out = git::run(
        Some(repo),
        &[
            "diff-tree",
            "-r",
            "--root",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-z",
            commit,
            "--",
        ],
    )?;
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The commits of `tip` that make the same change to the files `commit` touches, newest first:
/// not `commit` itself, nor what is in its history. A commit without a change has none.
pub(super) fn find(repo: &Path, commit: &str, tip: &str) -> Result<Vec<String>, String> {
    let files = files_of(repo, commit)?;
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let line = git::run(
        Some(repo),
        &["rev-list", "--parents", "-n", "1", commit, "--"],
    )?;
    let sides = format!("{tip}...{commit}");
    // Without its parents, the commit is alone on its side.
    let parents: Vec<String> = line
        .split_whitespace()
        .skip(1)
        .map(|p| format!("^{p}"))
        .collect();
    let mut args = vec![
        "--literal-pathspecs",
        "rev-list",
        "--cherry-mark",
        "--left-only",
        "--no-merges",
        "--full-history",
        &sides,
    ];
    args.extend(parents.iter().map(String::as_str));
    args.push("--");
    if files.len() <= MAX_PATHS {
        args.extend(files.iter().map(String::as_str));
    }
    let out = git::run(Some(repo), &args)?;
    Ok(out
        .lines()
        .filter_map(|l| l.strip_prefix('='))
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixture::Repo;

    #[test]
    fn the_same_change_is_found_under_another_commit() -> Result<(), String> {
        let repo = Repo::new("same-patch")?;
        repo.commit(
            "base",
            &[("a.txt", Some("1\n2\n3\n")), ("b.txt", Some("b\n"))],
        )?;
        repo.git(&["checkout", "-q", "-b", "fork"])?;
        let ours = repo.commit("ours", &[("a.txt", Some("1\nX\n3\n"))])?;
        let other = repo.commit("other", &[("b.txt", Some("c\n"))])?;
        repo.git(&["checkout", "-q", "main"])?;
        // The same change to `a.txt`, along with one to another file.
        let theirs = repo.commit("t", &[("a.txt", Some("1\nX\n3\n")), ("n", Some("n\n"))])?;
        let tip = repo.commit("later", &[("a.txt", Some("0\n1\nX\n3\n"))])?;
        assert_eq!(find(repo.path(), &ours, &tip)?, [theirs]);
        assert!(find(repo.path(), &other, &tip)?.is_empty());
        // Itself, on its own branch, is not another commit.
        assert!(find(repo.path(), &ours, "fork")?.is_empty());
        let empty = repo.commit("empty", &[])?;
        assert!(find(repo.path(), &empty, "fork")?.is_empty());
        Ok(())
    }

    #[test]
    fn a_root_commit_is_compared_too() -> Result<(), String> {
        let repo = Repo::new("same-patch-root")?;
        let root = repo.commit("root", &[("a.txt", Some("1\n"))])?;
        repo.git(&["checkout", "-q", "--orphan", "again"])?;
        let again = repo.commit("again", &[("a.txt", Some("1\n"))])?;
        assert_eq!(find(repo.path(), &root, "again")?, [again]);
        Ok(())
    }
}
