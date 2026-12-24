//! Staging generated files: only the index changes, to exactly what the generators wrote.

use crate::git::{self, GeneratedFile};
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Notice, Refresh, RepoTab, Undo};

/// Takes the index from the tree `from` to the tree `to`, all of it or nothing: git refuses when
/// a file that differs between them was staged since, so neither this nor taking it back loses
/// one. What else was staged stays, and no file is touched.
pub(super) fn steps(from: &str, to: &str) -> Vec<Vec<String>> {
    OperationPlan::default()
        .git(&["read-tree", "-i", "-m", from, to])
        .encode()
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
                Ok(made.map(|tree| {
                    let undo = steps(&tree, &key.tree);
                    (steps(&key.tree, &tree), undo, files.len())
                }))
            },
            |tab, staged, ctx| {
                tab.test_lane.generators.staging = false;
                let (ops, undo, count) = match staged {
                    Ok(Some(staged)) => staged,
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
                    ops: ops.clone(),
                    refresh: Refresh::Status,
                    undo: Undo::Custom { undo, redo: ops },
                };
                tab.apply(action, ctx);
            },
        );
    }
}
