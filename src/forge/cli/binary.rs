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

    #[test]
    fn an_archive_is_asked_of_the_selected_repository_and_comes_back_as_bytes() -> Result<(), String>
    {
        let hosting = Hosting {
            forge: Forge::GitHub,
            host: "github.com".into(),
            path: "owner/repo".into(),
            web: "https://github.com".into(),
        };
        let mut got = Vec::new();
        let calls = recording::run(vec![Ok("UEsDBP8A".into())], || {
            got = hosting.tool_bytes(
                Path::new("."),
                &["api", "repos/owner/repo/actions/artifacts/7/zip"],
                1024,
            )?;
            Ok(())
        })?;
        assert_eq!(got, b"PK\x03\x04\xff\x00");
        assert_eq!(calls.len(), 1);
        assert!(
            calls[0]
                .args
                .iter()
                .any(|a| a == "repos/owner/repo/actions/artifacts/7/zip"),
            "{:?}",
            calls[0].args
        );
        Ok(())
    }
}
