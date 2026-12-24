//! Reading what a workspace's repositories have checked out, to write it down.

use std::collections::HashSet;
use std::path::Path;

use super::{Address, MAX_NAME, Manifest, Repository, Submodule, address, file};
use crate::git;

/// A repository as it is now, and what the manifest leaves out of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pinned {
    pub repository: Repository,
    /// Files changed or added and not committed, a submodule at another commit included.
    pub uncommitted: usize,
    /// No remote had the commit when last fetched or pushed to: someone else can't get it.
    pub unpublished: bool,
    /// Submodules checked out whose recorded commit no remote of theirs had either.
    pub unpublished_submodules: Vec<String>,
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
    let remotes: Vec<Address> = (super::remotes(repo)?.into_iter())
        .filter_map(|(name, urls)| {
            let url = urls.iter().find_map(|url| address::portable(url))?;
            Some(Address { name, url })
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
    // Only what a remote named in the manifest has can be had from there.
    let named: Vec<String> = (remotes.iter())
        .map(|remote| format!("refs/remotes/{}", remote.name))
        .collect();
    let named: Vec<&str> = named.iter().map(String::as_str).collect();
    let published = !named.is_empty() && held(repo, &commit, &named)?;
    let submodules = git::recorded_submodules(repo, &commit)?;
    let unpublished_submodules = (submodules.iter())
        .filter(|s| {
            let inside = repo.join(&s.path);
            match submodule_held(&inside, s, &remotes) {
                Ok(held) => !held,
                // One that is checked out hasn't the commit: it is a shallow one, say.
                Err(_) => inside.join(".git").exists(),
            }
        })
        .map(|s| s.path.clone())
        .collect();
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
        unpublished: !published,
        unpublished_submodules,
    })
}

/// Whether the place `submodule` is said to come from had its commit, asked of its checkout at
/// `inside`; `remotes` are those of the repository it is in. In one that isn't checked out git
/// answers for that repository, which hasn't the commit: nothing is known then, an error.
fn submodule_held(
    inside: &Path,
    submodule: &git::Submodule,
    remotes: &[Address],
) -> Result<bool, String> {
    let sources: HashSet<String> = (remotes.iter())
        .filter_map(|remote| address::joined(&remote.url, &submodule.url))
        .chain([submodule.url.clone()])
        .filter_map(|url| address::key(&url))
        .collect();
    let from_there = |urls: &[String]| {
        (urls.iter()).any(|url| address::key(url).is_some_and(|key| sources.contains(&key)))
    };
    let refs: Vec<String> = (super::remotes(inside)?.into_iter())
        .filter(|(_, urls)| from_there(urls))
        .map(|(name, _)| format!("refs/remotes/{name}"))
        .collect();
    if refs.is_empty() {
        // None of its remotes is that place. Any can be it only if its address says nothing, as
        // that of a folder.
        let anywhere = held(inside, &submodule.hash, &["refs/remotes"])?;
        return Ok(anywhere && sources.is_empty());
    }
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    held(inside, &submodule.hash, &refs)
}

/// Whether a ref under one of `refs` has `commit`.
fn held(repo: &Path, commit: &str, refs: &[&str]) -> Result<bool, String> {
    let mut args = vec![
        "for-each-ref",
        "--count=1",
        "--contains",
        commit,
        "--format=%(refname)",
    ];
    args.extend(refs);
    git::run(Some(repo), &args).map(|out| !out.trim().is_empty())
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
            // Room for the number, so that the name stays one a manifest may have.
            let mut first: String = repository.name.chars().take(MAX_NAME - 6).collect();
            while first.len() > file::MAX_NAME_BYTES - 6 {
                first.pop();
            }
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
