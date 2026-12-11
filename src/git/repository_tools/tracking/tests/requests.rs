//! The exact JSON each tracking request carries (#193): the operation saves it as the operand of
//! its `[APPLY, json]` step, so its bytes are what an undo journal on disk holds.
use super::*;

/// `value` as a JSON string.
fn quoted(value: &str) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

#[test]
fn the_requests_of_a_picked_upstream_are_the_same_json() -> Result<(), String> {
    let (repo, _hosts) = fixture("tracking-request-json")?;
    repo.git(&["config", "branch.main.remote", "origin"])?;
    repo.git(&["config", "branch.main.merge", "refs/heads/main"])?;
    let oid = repo
        .git(&["rev-parse", "refs/heads/main"])?
        .trim()
        .to_owned();
    let (config, catalog) = (config(repo.path())?, catalog_snapshot(repo.path())?);
    let requests = read(repo.path(), "main")?.requests(Some("refs/remotes/alice/topic"))?;
    let prior = r#"{"remote":["origin"],"merge":["refs/heads/main"]}"#;
    let desired = r#"{"remote":["alice"],"merge":["refs/heads/topic"]}"#;
    let target = r#""refs/remotes/alice/topic""#;
    let request = |expected: &str, desired: &str, target: &str, snapshots: Option<(&str, &str)>| {
        let (config, catalog) = snapshots.unwrap_or(("null", "null"));
        format!(
            r#"{{"branch":"main","oid":"{oid}","expected":{expected},"desired":{desired},"target":{target},"config":{config},"catalog":{catalog}}}"#
        )
    };
    let snapshots = (quoted(&config)?, quoted(&catalog)?);
    assert_eq!(
        requests,
        Requests {
            apply: request(prior, desired, target, Some((&snapshots.0, &snapshots.1))),
            undo: request(desired, prior, "null", None),
            redo: request(prior, desired, target, None),
        }
    );
    // Unsetting it: nothing desired, no target.
    let unset = read(repo.path(), "main")?.requests(None)?;
    let nothing = r#"{"remote":[],"merge":[]}"#;
    assert_eq!(
        unset,
        Requests {
            apply: request(prior, nothing, "null", Some((&snapshots.0, &snapshots.1))),
            undo: request(nothing, prior, "null", None),
            redo: request(prior, nothing, "null", None),
        }
    );
    Ok(())
}
