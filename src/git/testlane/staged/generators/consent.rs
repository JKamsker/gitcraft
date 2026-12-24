//! The user's consent to run a repository's generators, kept in the settings: a file of the
//! repository could be written by whoever writes the generators.

use serde::{Deserialize, Serialize};

/// The generators allowed in a repository: its folder and the digest of the definitions the
/// user was shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AllowedGenerators {
    pub repo: String,
    pub digest: String,
}

/// Whether the definitions of `digest` are the ones allowed in `repo`.
pub(crate) fn generators_allowed(allowed: &[AllowedGenerators], repo: &str, digest: &str) -> bool {
    allowed.iter().any(|a| a.repo == repo && a.digest == digest)
}

/// Allows the definitions of `digest` in `repo`, in place of those allowed there before; none
/// takes the consent back.
pub(crate) fn allow_generators(
    allowed: &mut Vec<AllowedGenerators>,
    repo: &str,
    digest: Option<&str>,
) {
    allowed.retain(|a| a.repo != repo);
    allowed.extend(digest.map(|digest| AllowedGenerators {
        repo: repo.to_owned(),
        digest: digest.to_owned(),
    }));
}
