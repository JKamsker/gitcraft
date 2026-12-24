//! Opening a manifest: which repository here has each commit, and a detached worktree at it.

use std::path::{Path, PathBuf};

use super::{Manifest, Repository, address};
use crate::across::{LOOK_WAIT, LOOKS, machine_key, runner};
use crate::git;

/// Reads nothing over the network: in a partial clone, asking for a commit that isn't there
/// would fetch it.
const OFFLINE: [(&str, &str); 1] = [("GIT_NO_LAZY_FETCH", "1")];

/// Whether a repository of a manifest can be opened here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// `repo` has the commit.
    Ready { repo: PathBuf },
    /// `repo` is the repository, but doesn't have the commit.
    NoCommit { repo: PathBuf },
    /// The commit records another commit of the submodule at `path` than the manifest does.
    OtherSubmodule { repo: PathBuf, path: String },
    /// No repository here has one of its remotes.
    NoRepository,
    /// `repo` couldn't be read.
    Failed { repo: PathBuf, why: String },
}

/// Looks for each repository of `manifest` among `known`, by its remotes. Of several, one that
/// has the commit is taken.
pub(crate) fn resolve(manifest: &Manifest, known: Vec<PathBuf>) -> Vec<Found> {
    let mut keys: Vec<Vec<String>> = vec![Vec::new(); known.len()];
    let done = runner::run_bounded(
        known.clone(),
        LOOKS,
        LOOK_WAIT,
        |repo: &PathBuf| machine_key(repo),
        |repo: PathBuf| git::remotes(&repo),
        || {},
    );
    for (i, remotes) in done {
        // One that is gone, or can't be read, isn't the one looked for.
        if let (Some(keys), Ok(remotes)) = (keys.get_mut(i), remotes) {
            keys.extend(remotes.iter().filter_map(|r| address::key(&r.url)));
        }
    }
    let find = |wanted: &Repository| {
        let urls: Vec<String> = (wanted.remotes.iter())
            .filter_map(|r| address::key(&r.url))
            .collect();
        let mut best = Found::NoRepository;
        for (repo, keys) in known.iter().zip(&keys) {
            if !keys.iter().any(|key| urls.contains(key)) {
                continue;
            }
            match check(repo, wanted) {
                ready @ Found::Ready { .. } => return ready,
                other if best == Found::NoRepository => best = other,
                _ => {}
            }
        }
        best
    };
    manifest.repositories.iter().map(find).collect()
}

/// Whether `repo` has what `wanted` names, whatever its remotes are.
pub(crate) fn check(repo: &Path, wanted: &Repository) -> Found {
    let repo = repo.to_owned();
    match look(&repo, wanted) {
        Ok(None) => Found::Ready { repo },
        Ok(Some(Lacks::Commit)) => Found::NoCommit { repo },
        Ok(Some(Lacks::Submodule(path))) => Found::OtherSubmodule { repo, path },
        Err(why) => Found::Failed { repo, why },
    }
}

/// What a repository doesn't have as the manifest says.
enum Lacks {
    Commit,
    Submodule(String),
}

fn look(repo: &Path, wanted: &Repository) -> Result<Option<Lacks>, String> {
    // A worktree is made where its repository is, and the folder for it is on this computer.
    if crate::remote::is_remote(repo) {
        return Err(crate::i18n::text("workspace-manifest-remote").into());
    }
    let named = format!("{}^{{commit}}", wanted.commit);
    let args = [
        "--no-replace-objects",
        "rev-parse",
        "--verify",
        "--quiet",
        &named,
    ];
    // The id itself back: not of a tag, nor of an object it only begins (a SHA-1 id in a
    // SHA-256 repository).
    let commit = git::run_env_codes(Some(repo), &args, &OFFLINE, &[0, 1])?;
    if commit.trim() != wanted.commit {
        return Ok(Some(Lacks::Commit));
    }
    let recorded = git::recorded_submodules(repo, &wanted.commit)?;
    let differs = (wanted.submodules.iter())
        .find(|s| !(recorded.iter()).any(|here| here.path == s.path && here.hash == s.commit));
    Ok(differs.map(|s| Lacks::Submodule(s.path.clone())))
}

/// Adds a worktree of `repo` at `folder`, which mustn't exist, detached at `wanted`'s commit.
pub(crate) fn create(repo: &Path, wanted: &Repository, folder: &Path) -> Result<(), String> {
    // A link to nowhere, or an empty folder, which git would take, is someone's too.
    if std::fs::symlink_metadata(folder).is_ok() {
        return Err(crate::i18n::message(
            "workspace-manifest-occupied",
            &[("path", folder.display().to_string().into())],
        ));
    }
    if let Some(Lacks::Commit) = look(repo, wanted)? {
        return Err(crate::i18n::text("workspace-manifest-no-commit").into());
    }
    let spelled = folder.to_string_lossy();
    git::prepare_worktree_folder(repo, &spelled)?;
    let args = [
        "worktree",
        "add",
        "--quiet",
        "--detach",
        "--",
        &spelled,
        &wanted.commit,
    ];
    git::run(Some(repo), &args)?;
    // A hook of the repository can have moved it since.
    let head = git::run(Some(folder), &["rev-parse", "HEAD"])?;
    if head.trim() == wanted.commit {
        Ok(())
    } else {
        Err(crate::i18n::text("workspace-manifest-moved").into())
    }
}
