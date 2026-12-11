//! The exact argv a tracking change saves (#193): one step each way, the marker and then the
//! request `View::requests` wrote (its bytes are pinned in `git::repository_tools::tracking`).
//! The expectations were taken from the producer before it built typed steps, so building it
//! typed changes no byte of a plan.
use super::*;
use crate::git::fixture::Repo;
use crate::git::repository_tools::tracking::read;

/// The `APPLY` marker, spelled out so the pins do not follow a change of the constant.
const APPLY: &str = "\0tracking";

fn step(json: &str) -> Vec<Vec<String>> {
    vec![vec![APPLY.to_owned(), json.to_owned()]]
}

#[test]
fn a_tracking_change_saves_the_same_argv() -> Result<(), String> {
    let repo = Repo::new("tracking-plan-argv")?;
    let tip = repo.commit("base", &[])?;
    repo.git(&[
        "remote",
        "add",
        "alice",
        "https://example.invalid/alice/repo",
    ])?;
    repo.git(&["update-ref", "refs/remotes/alice/topic", &tip])?;
    let view = read(repo.path(), "main")?;
    for selected in [Some("refs/remotes/alice/topic"), None] {
        let requests = view.requests(selected)?;
        assert_eq!(
            plan(&view, selected)?,
            Plan {
                ops: step(&requests.apply),
                undo: step(&requests.undo),
                redo: step(&requests.redo),
            }
        );
    }
    // A pick the view does not offer plans nothing.
    assert!(plan(&view, Some("refs/remotes/alice/absent")).is_err());
    Ok(())
}

/// Every step a tracking change saves reads back as the tracking change it was built as.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() -> Result<(), String> {
    use crate::repo::operations::read_back;
    let repo = Repo::new("tracking-plan-read-back")?;
    let tip = repo.commit("base", &[])?;
    repo.git(&[
        "remote",
        "add",
        "alice",
        "https://example.invalid/alice/repo",
    ])?;
    repo.git(&["update-ref", "refs/remotes/alice/topic", &tip])?;
    let view = read(repo.path(), "main")?;
    for selected in [Some("refs/remotes/alice/topic"), None] {
        let plan = plan(&view, selected)?;
        for steps in [plan.ops, plan.undo, plan.redo] {
            assert_eq!(read_back(&steps), ["tracking"]);
        }
    }
    Ok(())
}
