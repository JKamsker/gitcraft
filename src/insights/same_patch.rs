//! Finding a commit's change again on another branch, whatever its commit is called there: the
//! patch-ids `git rev-list --cherry-mark` compares, over the files the commit touches. Reads
//! only.

use std::path::Path;

use super::commits;
use crate::git;

/// With more files than this the whole history is compared rather than that of the files (the
/// command line stays short).
const MAX_PATHS: usize = 200;
/// So many commits with the same patch-id are compared line by line.
const MAX_COMPARED: usize = 20;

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
            "--end-of-options",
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
    let short = files.len() <= MAX_PATHS && !commits::too_long(files.iter().map(String::as_str));
    let files = if short { &files[..] } else { &[] };
    args.extend(files.iter().map(String::as_str));
    let out = git::run(Some(repo), &args)?;
    let alike: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix('=')).collect();
    if alike.is_empty() {
        return Ok(Vec::new());
    }
    // Patch-ids leave whitespace out: indenting a line and taking the indent back are the same
    // to them.
    let ours = edits(repo, commit, files)?;
    let cut = commits::is_shallow(repo)?;
    let mut found = Vec::new();
    for hash in alike.into_iter().take(MAX_COMPARED) {
        // Where the history was cut off, a commit seems to add every file there is.
        let whole = cut && commits::resolve(repo, &format!("{hash}^"))?.is_none();
        if !whole && edits(repo, hash, files)? == ours {
            found.push(hash.to_owned());
        }
    }
    Ok(found)
}

/// What `commit` changes in `files` (in all, when none is given), line by line as Git says it,
/// but not where.
fn edits(repo: &Path, commit: &str, files: &[String]) -> Result<Vec<String>, String> {
    let mut args = vec![
        "--literal-pathspecs",
        "diff-tree",
        "-r",
        "--root",
        "--no-commit-id",
        "-p",
        "-U0",
        "--no-renames",
        "--no-textconv",
        "--no-ext-diff",
        "--ignore-submodules=none",
        "--end-of-options",
        commit,
        "--",
    ];
    args.extend(files.iter().map(String::as_str));
    let out = git::run(Some(repo), &args)?;
    // A line of a file is said after `+` or `-`.
    let place = |line: &&str| line.starts_with("@@ ") || line.starts_with("index ");
    let lines = out.split('\n').filter(|line| !place(line));
    Ok(lines.map(str::to_owned).collect())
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

    #[test]
    fn whitespace_alone_is_a_change() -> Result<(), String> {
        let repo = Repo::new("same-patch-space")?;
        repo.commit("base", &[("a.py", Some("if x:\n    y()\nz()\n"))])?;
        repo.git(&["checkout", "-q", "-b", "fork"])?;
        let ours = repo.commit("in", &[("a.py", Some("if x:\n    y()\n    z()\n"))])?;
        repo.commit("out", &[("a.py", Some("if x:\n    y()\nz()\n"))])?;
        assert!(find(repo.path(), &ours, "fork")?.is_empty());
        let again = repo.commit("again", &[("a.py", Some("if x:\n    y()\n    z()\n"))])?;
        repo.git(&["checkout", "-q", "main"])?;
        repo.git(&["cherry-pick", &ours])?;
        repo.git(&["commit", "-q", "--amend", "-m", "theirs"])?;
        assert_eq!(find(repo.path(), &again, "main")?, [repo.rev("main")?]);
        Ok(())
    }

    #[test]
    fn where_the_history_is_cut_nothing_is_the_same() -> Result<(), String> {
        let repo = Repo::new("same-patch-shallow")?;
        repo.commit("base", &[("b.txt", Some("b\n"))])?;
        repo.git(&["branch", "aside"])?;
        repo.commit("theirs", &[("a.txt", Some("a\n"))])?;
        let later = repo.commit("later", &[("c.txt", Some("c\n"))])?;
        repo.git(&["checkout", "-q", "aside"])?;
        let ours = repo.commit("ours", &[("a.txt", Some("a\n"))])?;
        std::fs::write(repo.path().join(".git/shallow"), format!("{later}\n"))
            .map_err(|e| e.to_string())?;
        assert!(commits::is_shallow(repo.path())?);
        assert!(find(repo.path(), &ours, "main")?.is_empty());
        Ok(())
    }
}
