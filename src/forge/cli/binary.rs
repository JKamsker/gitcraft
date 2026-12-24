//! A forge tool run whose answer is a file (an artifact's archive), not text.

use super::*;

/// [`run`], with stdout as raw bytes: at most `limit` of them, a longer answer being refused.
pub(in crate::forge) fn run_bytes(
    tool: &str,
    noun: &str,
    repo: &Path,
    hosting: &Hosting,
    args: &[&str],
    limit: usize,
) -> Result<Vec<u8>, String> {
    let (cmd, start_error) = prepared(tool, noun, repo, hosting, args)?;
    // Recorded answers are text: a file's bytes are recorded in base64.
    #[cfg(test)]
    if let Some(answer) = recording::answer(&cmd, None) {
        use base64::Engine;
        return answer.and_then(|text| {
            base64::engine::general_purpose::STANDARD
                .decode(text)
                .map_err(|e| e.to_string())
        });
    }
    let options = crate::processes::Options {
        output_limit: limit,
        ..bounded_options(TOOL_TIMEOUT, None)
    };
    let out = completed(
        tool,
        TOOL_TIMEOUT,
        dispatch(cmd, options, start_error, crate::processes::run_checked),
    )?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        // What it said is on stderr; a refusal's body on stdout may be anything.
        Err(failure(tool, &out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ci::Project;
    use crate::ci::deployments::{Artifact, artifact_archive};

    #[test]
    fn each_forge_is_asked_for_its_archive() -> Result<(), String> {
        for (forge, host, path, endpoint) in [
            (
                Forge::GitHub,
                "github.com",
                "owner/repo",
                "repos/owner/repo/actions/artifacts/7/zip",
            ),
            (
                Forge::GitLab,
                "gitlab.com",
                "group/sub/repo",
                "projects/group%2Fsub%2Frepo/jobs/7/artifacts",
            ),
        ] {
            let project = Project {
                forge,
                host: host.into(),
                path: path.into(),
            };
            let artifact = Artifact {
                id: 7,
                ..Artifact::default()
            };
            let mut got = Vec::new();
            let calls = recording::run(vec![Ok("UEsDBP8A".into())], || {
                got = artifact_archive(Path::new("."), &project, &artifact, 1024)?;
                Ok(())
            })?;
            assert_eq!(got, b"PK\x03\x04\xff\x00");
            let [call] = calls.as_slice() else {
                return Err(format!("{} calls", calls.len()));
            };
            assert!(call.args.iter().any(|a| a == endpoint), "{:?}", call.args);
        }
        Ok(())
    }
}
