//! Reading what a workspace's repositories have checked out, to write it down.

use std::collections::HashSet;
use std::path::Path;

use super::{Address, Manifest, Repository, Submodule, address, file};
use crate::git;

/// A repository as it is now, and what the manifest leaves out of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pinned {
    pub repository: Repository,
    /// Files changed or added and not committed, a submodule at another commit included.
    pub uncommitted: usize,
    /// No remote had the commit when last fetched or pushed to: someone else can't get it.
    pub unpublished: bool,
}

/// What is checked out in `repo` now.
pub(crate) fn pin(repo: &Path) -> Result<Pinned, String> {
    let read = |args: &[&str]| git::run(Some(repo), args);
    let commit = read(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .map_err(|e| match read(&["rev-parse", "--git-dir"]) {
            Ok(_) => crate::i18n::text("workspace-manifest-unborn").to_owned(),
            Err(_) => e,
        })?
        .trim()
        .to_owned();
    let branch = git::run_ok_codes(
        Some(repo),
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        &[0, 1],
    )?;
    let remotes = (git::remotes(repo)?.into_iter())
        .filter_map(|remote| {
            let url = address::portable(&remote.url)?;
            Some(Address {
                name: remote.name,
                url,
            })
        })
        .collect();
    let changes = read(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ])?;
    let holders = read(&[
        "for-each-ref",
        "--count=1",
        "--contains",
        &commit,
        "--format=%(refname)",
        "refs/remotes",
    ])?;
    let submodules = git::recorded_submodules(repo, &commit)?;
    Ok(Pinned {
        repository: Repository {
            name: folder(repo),
            branch: Some(branch.trim().to_owned()).filter(|b| !b.is_empty()),
            remotes,
            submodules: submodules
                .into_iter()
                .map(|s| Submodule {
                    path: s.path,
                    commit: s.hash,
                    url: address::submodule(&s.url),
                })
                .collect(),
            commit,
        },
        uncommitted: changes.split('\0').filter(|c| !c.is_empty()).count(),
        unpublished: holders.trim().is_empty(),
    })
}

/// The folder's own name, made one that every system takes.
fn folder(repo: &Path) -> String {
    let name = repo.file_name().unwrap_or_default().to_string_lossy();
    if file::folder_name(&name) {
        return name.into_owned();
    }
    let kept = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-');
    let plain: String = (name.chars().take(60))
        .map(|c| if kept(c) { c } else { '-' })
        .collect();
    let plain = plain.trim_matches(['-', '.', ' ']).to_owned();
    if file::folder_name(&plain) {
        plain
    } else {
        "repository".to_owned()
    }
}

/// The manifest of a workspace, its repositories' names made different from each other.
pub(crate) fn assemble(
    name: &str,
    label: Option<String>,
    pinned: impl IntoIterator<Item = Repository>,
) -> Manifest {
    let mut taken = HashSet::new();
    let repositories = (pinned.into_iter())
        .map(|mut repository| {
            let first = repository.name.clone();
            let mut n = 2;
            while !taken.insert(repository.name.to_lowercase()) {
                repository.name = format!("{first}-{n}");
                n += 1;
            }
            repository
        })
        .collect();
    Manifest::new(name.to_owned(), label, repositories)
}
