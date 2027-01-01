//! What `git reset --keep` takes from the index: it keeps the files as they are, but a version that
//! was staged and isn't the file's any more is nowhere else.

use std::collections::HashSet;
use std::path::Path;

/// Refuses a `git reset --keep` while a file is staged otherwise than it is in HEAD, in the
/// commit it goes to and on disk. Any other command passes.
pub(super) fn check(repo: &Path, op: &[String]) -> Result<(), String> {
    let Some((there, to)) = super::reset::target(op) else {
        return Ok(());
    };
    let there = there.map_or_else(Vec::new, |folder| vec!["-C", folder]);
    // Conflicts are left out: git refuses the reset during a merge.
    let differ = |from: &[&str]| -> Result<HashSet<String>, String> {
        let diff = [
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-relative",
            "--ignore-submodules=all",
            "--diff-filter=u",
        ];
        let out = crate::git::run(Some(repo), &[&there, &diff[..], from, &["--"]].concat())?;
        let paths = out.split('\0').filter(|path| !path.is_empty());
        Ok(paths.map(str::to_owned).collect())
    };
    let mut only: Vec<String> = Vec::new();
    for (i, from) in [&["--cached", "HEAD"][..], &[], &["--cached", to]]
        .into_iter()
        .enumerate()
    {
        let paths = differ(from)?;
        if i == 0 {
            only.extend(paths);
        } else {
            only.retain(|path| paths.contains(path));
        }
        if only.is_empty() {
            return Ok(());
        }
    }
    only.sort();
    Err(crate::i18n::message(
        "repo-reset-staged-only",
        &[
            ("count", only.len().into()),
            ("files", super::reset::named(&only).into()),
        ],
    ))
}
