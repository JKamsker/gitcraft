use super::*;

/// Refuses `git worktree remove <folder>`, unless forced, when the commit checked out there (or one
/// before it) is on no branch, tag or remote branch: git deletes the worktree's HEAD with it, the
/// only thing that holds it, and says nothing. Commits only its log still names are not looked for. Read from git's list, which also knows a worktree
/// whose folder is away. Any other command passes.
pub(super) fn check_worktree_removal(
    op: &[String],
    list: impl FnOnce() -> Result<Vec<git::Worktree>, String>,
    run: impl FnOnce(&[&str]) -> Result<String, String>,
) -> Result<(), String> {
    let words: Vec<&str> = op.iter().map(String::as_str).collect();
    let (["worktree", "remove", folder] | ["worktree", "remove", "--", folder]) = words.as_slice()
    else {
        return Ok(());
    };
    let Some(head) = list()?
        .into_iter()
        .find(|w| crate::remote::git_path(&w.path) == *folder)
        .filter(|w| w.branch.is_none() && !w.bare && w.head.bytes().any(|b| b != b'0'))
        .map(|w| w.head)
    else {
        return Ok(());
    };
    let count = run(&[
        "rev-list",
        "--count",
        &head,
        "--not",
        "--branches",
        "--tags",
        "--remotes",
        "--",
    ])?;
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
