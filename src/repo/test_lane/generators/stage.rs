//! Staging generated files: only the index changes, to exactly what the generators wrote.

use std::collections::BTreeSet;

use crate::git;
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Refresh, RepoTab, Undo};

/// The most bytes of paths one command is given (Windows takes 32 KiB in all).
const PATHS_PER_COMMAND: usize = 16 * 1024;

/// Sets `paths` in the index to what the tree `to` has (nothing, for one it hasn't), once all of
/// them are as the tree `from` has them: something staged over them since is never lost, neither
/// by this nor by taking it back.
pub(super) fn stage_steps(from: &str, to: &str, paths: &BTreeSet<String>) -> Vec<Vec<String>> {
    let mut chunks: Vec<Vec<&str>> = Vec::new();
    let mut room = 0;
    for path in paths {
        if path.len() + 3 > room || chunks.is_empty() {
            chunks.push(Vec::new());
            room = PATHS_PER_COMMAND;
        }
        room = room.saturating_sub(path.len() + 3);
        if let Some(chunk) = chunks.last_mut() {
            chunk.push(path);
        }
    }
    let unchanged = [
        "--literal-pathspecs",
        "diff-index",
        "--cached",
        "--quiet",
        from,
        "--",
    ];
    let source = format!("--source={to}");
    let restore = ["--literal-pathspecs", "restore", "--staged", &source, "--"];
    let mut plan = OperationPlan::default();
    for chunk in &chunks {
        plan = plan.git(&[&unchanged[..], chunk].concat());
    }
    for chunk in &chunks {
        plan = plan.git(&[&restore[..], chunk].concat());
    }
    plan.encode()
}

impl RepoTab {
    /// Stages the files picked, once the result is confirmed to be of what is staged now.
    pub(super) fn stage_generated(&mut self, ctx: &egui::Context) {
        let state = &mut self.test_lane.generators;
        let Some(Ok(checked)) = &state.result else {
            return;
        };
        if state.busy() || state.picked.is_empty() || self.busy_op.is_some() {
            return;
        }
        let paths = state.picked.clone();
        let (allowed, key) = (checked.allowed.clone(), checked.check.key.clone());
        let generated = checked.check.generated.clone();
        state.staging = true;
        let path = self.path.clone();
        self.then_or(
            ctx,
            false,
            |_| None,
            move || {
                git::generators_current(&path, &allowed, &key).then(|| {
                    (
                        stage_steps(&key.tree, &generated, &paths),
                        stage_steps(&generated, &key.tree, &paths),
                        paths.len(),
                    )
                })
            },
            |tab, steps, ctx| {
                tab.test_lane.generators.staging = false;
                let Some((ops, undo, count)) = steps else {
                    tab.test_lane.generators.stale = true;
                    return;
                };
                let label = format!(
                    "Take {count} generated {} into the index",
                    if count == 1 { "file" } else { "files" }
                );
                let undo = Undo::Custom {
                    undo,
                    redo: ops.clone(),
                };
                let action = Action::UndoableOps {
                    label,
                    ops,
                    refresh: Refresh::Status,
                    undo,
                };
                tab.apply(action, ctx);
            },
        );
    }
}
