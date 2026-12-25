//! Staging generated files: only the index changes, to exactly what the generators wrote.

use crate::git::{self, GeneratedFile};
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Notice, Refresh, RepoTab, Undo};

/// Takes the patch in `file` into the index, and what takes it back: each is refused as a whole
/// when one of its files was staged otherwise since. What else was staged stays, and no file is
/// touched.
pub(super) fn steps(file: &str) -> [Vec<Vec<String>>; 2] {
    let apply = |args: &[&str]| OperationPlan::default().git(args).encode();
    [
        apply(&["apply", "--cached", file]),
        apply(&["apply", "--cached", "--reverse", file]),
    ]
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
                let made = git::patch_of_generated(&path, &allowed, (&key, &generated), &files)?;
                let patch = made.map(|patch| git::save_patch_for(&path, &patch));
                Ok((patch.transpose()?).map(|patch| (steps(&patch), files.len())))
            },
            |tab, staged, ctx| {
                tab.test_lane.generators.staging = false;
                let ([ops, undo], count) = match staged {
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
