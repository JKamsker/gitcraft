//! Downloading what a run uploaded.

use super::*;

/// The archive (a ZIP) of `artifact`, refused past `limit` bytes.
pub(crate) fn artifact_archive(
    repo: &Path,
    project: &Project,
    artifact: &Artifact,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let hosting = project.hosting();
    let id = artifact.id;
    match project.forge {
        Forge::GitHub => {
            let endpoint = format!("repos/{}/actions/artifacts/{id}/zip", project.path);
            hosting.tool_bytes(repo, &["api", &endpoint], limit)
        }
        // GitLab keeps one archive per job, whose id the artifact goes by.
        Forge::GitLab => {
            let path = project.path.replace('/', "%2F");
            let endpoint = format!("projects/{path}/jobs/{id}/artifacts");
            hosting.tool_bytes(
                repo,
                &["api", "--hostname", &project.host, &endpoint],
                limit,
            )
        }
        Forge::Forgejo | Forge::Gitea | Forge::Azure | Forge::Bitbucket => {
            Err(no_deployments(project.forge))
        }
    }
}
