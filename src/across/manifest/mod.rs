//! Workspace manifests: the exact commits of a workspace's repositories in one small file
//! (`gitcraft-workspace.json`), to open the same combination elsewhere, each commit in a new
//! detached worktree of a repository already there.
//!
//! It says what was checked out and where that came from, nothing about building it. A commit
//! that isn't there is reported: nothing is fetched and no branch stands in for it.

mod address;
mod file;
mod open;
mod pin;

pub(crate) use file::{read, write};
pub(crate) use open::{Found, check, create, resolve};
pub(crate) use pin::{Pinned, assemble, pin};

use serde::{Deserialize, Serialize};

/// The name a manifest is saved under unless another is typed.
pub(crate) const FILE_NAME: &str = "gitcraft-workspace.json";

/// What the file says it is, so that another JSON file isn't taken for one.
const FORMAT: &str = "gitcraft-workspace";
/// The newest version read and the one written. A later one may mean something this can't
/// follow, so it is refused rather than opened in part.
const VERSION: u32 = 1;
/// The most repositories one manifest may list.
const MAX_REPOSITORIES: usize = 200;
/// The longest a name or a label may be, in characters.
const MAX_NAME: usize = 100;

/// The labels offered; any other short text in a file is kept and shown as it is.
pub(crate) const LABELS: [&str; 2] = ["known-working", "customer-reproduction"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Manifest {
    format: String,
    version: u32,
    /// The workspace's name.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub repositories: Vec<Repository>,
}

/// One repository at one commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Repository {
    /// Its folder's name when opened: a plain name, unlike the others' in any case.
    pub name: String,
    /// The whole commit id.
    pub commit: String,
    /// The branch it was on, for people: opening never looks at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Where it can be had, without credentials or folders of the machine it was made on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remotes: Vec<Address>,
    /// The submodule commits that `commit` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub submodules: Vec<Submodule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Address {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Submodule {
    pub path: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl Manifest {
    fn new(name: String, label: Option<String>, repositories: Vec<Repository>) -> Self {
        Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            name,
            label,
            repositories,
        }
    }
}

#[cfg(test)]
mod tests;
