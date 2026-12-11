//! What changing a branch's tracking runs, and how it is undone and redone: one step each, the
//! change gitcraft applies itself (not Git), carrying the request `View::requests` wrote. The
//! steps are typed (`OperationPlan::tracking_apply`), and saved as the argv they encode to: the
//! git layer, which cannot see `OperationPlan`, writes only the requests.

use crate::git::repository_tools::tracking::View;
use crate::repo::operations::OperationPlan;

/// What a tracking change runs, and how it is undone and redone.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub ops: Vec<Vec<String>>,
    pub undo: Vec<Vec<String>>,
    pub redo: Vec<Vec<String>>,
}

/// Tracking the remote branch `selected` (none: tracking nothing), as `view` read the branch.
pub(super) fn plan(view: &View, selected: Option<&str>) -> Result<Plan, String> {
    let requests = view.requests(selected)?;
    let step = |json: String| OperationPlan::default().tracking_apply(&json).encode();
    Ok(Plan {
        ops: step(requests.apply),
        undo: step(requests.undo),
        redo: step(requests.redo),
    })
}

#[cfg(test)]
#[path = "plans_argv_tests.rs"]
mod argv_tests;
