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
        |repo: PathBuf| super::remotes(&repo),
        || {},
    );
    for (i, remotes) in done {
        // One that is gone, or can't be read, isn't the one looked for.
        if let (Some(keys), Ok(remotes)) = (keys.get_mut(i), remotes) {
            let urls = remotes.iter().flat_map(|(_, urls)| urls);
            keys.extend(urls.filter_map(|url| address::key(url)));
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
    match other_submodule(repo, wanted) {
        Ok(differs) => Ok(differs.map(Lacks::Submodule)),
        // The commit is there and its files aren't: git gets those when it is checked out.
        Err(_) if partial(repo) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The path of a submodule of which the commit records another commit than `wanted` says.
fn other_submodule(repo: &Path, wanted: &Repository) -> Result<Option<String>, String> {
    if wanted.submodules.is_empty() {
        return Ok(None);
    }
    let recorded = git::recorded_submodules(repo, &wanted.commit)?;
    let differs = (wanted.submodules.iter())
        .find(|s| !(recorded.iter()).any(|here| here.path == s.path && here.hash == s.commit));
    Ok(differs.map(|s| s.path.clone()))
}

/// Whether `repo` was cloned without some of its objects.
fn partial(repo: &Path) -> bool {
    let named = r"^(extensions\.partialclone|remote\..*\.promisor)$";
    git::run(Some(repo), &["config", "--get-regexp", named]).is_ok()
}

/// Adds a worktree of `repo` at `folder`, which mustn't exist, detached at `wanted`'s commit.
/// What git complained of although the worktree is there is returned.
pub(crate) fn create(
    repo: &Path,
    wanted: &Repository,
    folder: &Path,
) -> Result<Option<String>, String> {
    // A link to nowhere, or an empty folder, which git would take, is someone's too.
    if std::fs::symlink_metadata(folder).is_ok() {
        return Err(crate::i18n::message(
            "workspace-manifest-occupied",
            &[("path", folder.display().to_string().into())],
        ));
    }
    match look(repo, wanted)? {
        None => {}
        Some(Lacks::Commit) => {
            return Err(crate::i18n::text("workspace-manifest-no-commit").into());
        }
        Some(Lacks::Submodule(path)) => {
            return Err(crate::i18n::message(
                "workspace-manifest-other-submodule",
                &[
                    ("path", repo.display().to_string().into()),
                    ("submodule", path.into()),
                ],
            ));
        }
    }
    let spelled = folder.to_string_lossy();
    git::prepare_worktree_folder(repo, &spelled)?;
    let add = [
        "worktree",
        "add",
        "--quiet",
        "--detach",
        "--",
        &spelled,
        &wanted.commit,
    ];
    let complaint = git::run(Some(repo), &add).err();
    // Git takes back a worktree it can't check out. One that is still there is whole: only the
    // `post-checkout` hook, which comes last, failed.
    if let Some(complaint) = &complaint
        && !folder.join(".git").is_file()
    {
        return Err(complaint.clone());
    }
    // A hook of the repository can have moved it since.
    let head = git::run(Some(folder), &["rev-parse", "HEAD"])?;
    if head.trim() == wanted.commit {
        // Nor on a branch, which would move with what is committed there.
        let detach = ["update-ref", "--no-deref", "HEAD", &wanted.commit];
        git::run(Some(folder), &detach)?;
        // A clone without its trees couldn't say before it had them.
        match other_submodule(folder, wanted)? {
            Some(submodule) => Err(crate::i18n::message(
                "workspace-manifest-made-other-submodule",
                &[
                    ("path", folder.display().to_string().into()),
                    ("submodule", submodule.into()),
                ],
            )),
            None => Ok(complaint),
        }
    } else {
        Err(crate::i18n::message(
            "workspace-manifest-moved",
            &[("path", folder.display().to_string().into())],
        ))
    }
}
