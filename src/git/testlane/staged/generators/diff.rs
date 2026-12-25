//! The diff of one generated file, read when it is unfolded.

use crate::git::{self, LITERAL_PATHS};
use std::path::Path;

/// A larger file's diff isn't read.
const MAX_DIFF_BLOB: u64 = 1024 * 1024;
const MAX_DIFF_LINES: usize = 2000;

/// The patch from the staged `path` to the generated one, its first lines; an error says why
/// it isn't shown.
pub(crate) fn generated_diff(
    repo: &Path,
    staged: &str,
    generated: &str,
    path: &str,
) -> Result<Vec<String>, String> {
    let sizes = git::run(
        Some(repo),
        &[LITERAL_PATHS, "ls-tree", "-l", "-z", generated, "--", path],
    )?;
    let before = git::run(
        Some(repo),
        &[LITERAL_PATHS, "ls-tree", "-l", "-z", staged, "--", path],
    )?;
    // Its files are listed, and shown, on their own.
    if [&sizes, &before]
        .iter()
        .any(|row| row.starts_with("040000"))
    {
        return Err(crate::i18n::text("generators-diff-folder").into());
    }
    let large = [&sizes, &before].into_iter().any(|row| {
        row.split_once('\t')
            .and_then(|(entry, _)| entry.split_whitespace().last())
            .and_then(|size| size.parse::<u64>().ok())
            .is_some_and(|size| size > MAX_DIFF_BLOB)
    });
    if large {
        return Err(crate::i18n::text("generators-diff-large").into());
    }
    let patch = git::run(
        Some(repo),
        &[
            LITERAL_PATHS,
            "diff-tree",
            "-p",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            staged,
            generated,
            "--",
            path,
        ],
    )?;
    let mut lines: Vec<String> = patch
        .lines()
        .take(MAX_DIFF_LINES + 1)
        .map(str::to_owned)
        .collect();
    if lines.len() > MAX_DIFF_LINES {
        lines[MAX_DIFF_LINES] = "…".to_owned();
    }
    Ok(lines)
}
