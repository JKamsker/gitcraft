//! Staging generated files: only the index changes, to exactly what the generators wrote.

use crate::git::{self, GeneratedFile};
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Notice, Refresh, RepoTab, Undo};

/// Takes the index from the tree `from` to the tree `to`, all of it or nothing: git refuses when
/// a file that differs between them was staged since, so neither this nor taking it back loses
/// one. What else was staged stays, and no file is touched.
pub(super) fn step(from: &str, to: &str) -> OperationPlan {
    OperationPlan::default().git(&["read-tree", "-i", "-m", from, to])
}

/// Stages the tree `to`. The files that are only announced so far are none to git's check.
pub(super) fn stage_steps(from: &str, to: &str, announced: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut plan = OperationPlan::default();
    for paths in announced {
        let mut forget = vec!["update-index", "--force-remove", "--"];
        forget.extend(paths.iter().map(String::as_str));
        plan = plan.git(&forget);
    }
    let mut steps = plan.encode();
    steps.extend(step(from, to).encode());
    steps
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
        let files: Vec<GeneratedFile> = (checked.check.reports.iter())
            .flat_map(|report| &report.files)
            .filter(|file| state.picked.contains(&file.path))
            .cloned()
            .collect();
        let (allowed, key) = (checked.allowed.clone(), checked.check.key.clone());
        let generated = checked.check.generated.clone();
        state.staging = true;
        let path = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
            move || {
                let made = git::tree_with_generated(&path, &allowed, (&key, &generated), &files)?;
                Ok(made.map(|made| {
                    (
                        stage_steps(&key.tree, &made.tree, &made.announced),
                        step(&made.tree, &key.tree).encode(),
                        step(&key.tree, &made.tree).encode(),
                        files.len(),
                    )
                }))
            },
            |tab, steps, ctx| {
                tab.test_lane.generators.staging = false;
                let (ops, undo, redo, count) = match steps {
                    Ok(Some(steps)) => steps,
                    Ok(None) => {
                        tab.test_lane.generators.stale = true;
                        return;
                    }
                    Err(error) => {
                        tab.status = Some(Notice::plain((error, true)));
                        return;
                    }
                };
                let label = format!(
                    "Take {count} generated {} into the index",
                    if count == 1 { "file" } else { "files" }
                );
                let action = Action::UndoableOps {
                    label,
                    ops,
                    refresh: Refresh::Status,
                    undo: Undo::Custom { undo, redo },
                };
                tab.apply(action, ctx);
            },
        );
    }
}
