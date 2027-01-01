use std::path::Path;

/// Refuses `git worktree remove <folder>`, unless forced, when the commit checked out there (or
/// one before it) is on no branch, tag or remote branch: git deletes the worktree's HEAD with it,
/// the only thing that holds it, and says nothing. Commits only its log still names are not
/// looked for. Read from git's list, which also knows a worktree whose folder is away. Any other
/// command passes.
pub(super) fn check(repo: &Path, op: &[String]) -> Result<(), String> {
    let words: Vec<&str> = op.iter().map(String::as_str).collect();
    let (["worktree", "remove", folder] | ["worktree", "remove", "--", folder]) = words.as_slice()
    else {
        return Ok(());
    };
    let Some(head) = crate::git::worktree_list(repo, None)?
        .into_iter()
        .find(|w| is_at(repo, &w.path, folder))
        .filter(|w| w.branch.is_none() && !w.bare && w.head.bytes().any(|b| b != b'0'))
        .map(|w| w.head)
    else {
        return Ok(());
    };
    let count = crate::git::run(
        Some(repo),
        &[
            "rev-list",
            "--count",
            &head,
            "--not",
            "--branches",
            "--tags",
            "--remotes",
            "--",
        ],
    )?;
    let count: usize = count.trim().parse().unwrap_or(1);
    if count == 0 {
        return Ok(());
    }
    Err(crate::i18n::message(
        "repo-worktree-remove-loose-commits",
        &[
            ("count", count.into()),
            ("head", crate::repo::short(&head).to_owned().into()),
        ],
    ))
}

/// Whether git lists the worktree at `folder` (as a command names it) as `listed`: on Windows it
/// writes `C:/x` for `C:\x`, and whole names for short ones.
fn is_at(repo: &Path, listed: &Path, folder: &str) -> bool {
    use crate::git::worktree_cleanup::files::real;
    crate::remote::git_path(listed) == folder
        || !crate::remote::is_remote(repo) && real(listed) == real(&repo.join(folder))
}
