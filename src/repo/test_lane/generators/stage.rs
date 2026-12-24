//! Staging generated files: only the index changes, to exactly what the generators wrote.

use std::collections::BTreeSet;

use crate::git::{self, GeneratedFile, GeneratorReport};
use crate::repo::operations::OperationPlan;
use crate::repo::{Action, Refresh, RepoTab, Undo};

/// The most bytes of paths one command is given (Windows takes 32 KiB in all).
const PATHS_PER_COMMAND: usize = 16 * 1024;

/// Chunks of `paths` that each fit on one command line.
fn chunks<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<Vec<&'a str>> {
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
    chunks
}

/// The files of `reports` to stage for the ones `picked`: with a file, those it takes the place
/// of too (`out/a` for `out/a/b`), as an index can't hold both.
pub(super) fn chosen(reports: &[GeneratorReport], picked: &BTreeSet<String>) -> Vec<GeneratedFile> {
    let below = |path: &str, folder: &str| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    let put: Vec<&str> = (reports.iter().flat_map(|report| &report.files))
        .filter(|file| file.change != 'D' && picked.contains(&file.path))
        .map(|file| file.path.as_str())
        .collect();
    (reports.iter().flat_map(|report| &report.files))
        .filter(|file| {
            let replaced = |other: &&str| below(other, &file.path) || below(&file.path, other);
            picked.contains(&file.path) || (file.change == 'D' && put.iter().any(|p| replaced(&p)))
        })
        .cloned()
        .collect()
}

/// Sets `files` in the index to what the tree `to` has, those of the change `gone` to nothing,
/// once all of them are as the tree `from` has them: something staged over them since is never
/// lost, neither by this nor by taking it back.
pub(super) fn stage_steps(
    from: &str,
    to: &str,
    files: &[GeneratedFile],
    gone: char,
) -> Vec<Vec<String>> {
    let unchanged = [
        "--literal-pathspecs",
        "diff-index",
        "--cached",
        "--quiet",
        // A file only announced with `git add -N` isn't staged yet.
        "--ita-invisible-in-index",
        from,
        "--",
    ];
    let remove = ["update-index", "--force-remove", "--"];
    let source = format!("--source={to}");
    let restore = ["--literal-pathspecs", "restore", "--staged", &source, "--"];
    let paths = |wanted: fn(bool) -> bool| {
        let files = files.iter().filter(move |file| wanted(file.change == gone));
        files.map(|file| file.path.as_str())
    };
    let mut plan = OperationPlan::default();
    for (command, paths) in [
        (&unchanged[..], chunks(paths(|_| true))),
        // First, as a file may be where one of these had its folder.
        (&remove[..], chunks(paths(|gone| gone))),
        (&restore[..], chunks(paths(|gone| !gone))),
    ] {
        for chunk in &paths {
            plan = plan.git(&[command, chunk].concat());
        }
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
        let files = chosen(&checked.check.reports, &state.picked);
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
                        stage_steps(&key.tree, &generated, &files, 'D'),
                        stage_steps(&generated, &key.tree, &files, 'A'),
                        files.len(),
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
