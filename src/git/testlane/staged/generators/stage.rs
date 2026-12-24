//! The tree that staging generated files makes of the index. The index itself is then changed by
//! one command, so all of them are staged or none is.

use super::{GeneratedFile, StagedKey, generators_current};
use crate::git::{self, LITERAL_PATHS};
use std::collections::BTreeSet;
use std::path::Path;

/// The most bytes of paths one command is given (Windows takes 32 KiB in all).
const PATHS_PER_COMMAND: usize = 16 * 1024;

/// The staged tree with `files` as `generated` has them; none when what is staged is no longer
/// what `key` was taken of.
pub(crate) fn tree_with_generated(
    repo: &Path,
    allowed: &str,
    (key, generated): (&StagedKey, &str),
    files: &[GeneratedFile],
) -> Result<Option<String>, String> {
    if !generators_current(repo, allowed, key) {
        return Ok(None);
    }
    // The staged tree has none of the added ones, so the index has them without their contents
    // (`git add -N`). Git can't take them in one step with the others, nor back.
    let added = files.iter().filter(|file| file.change == 'A');
    let added: BTreeSet<&str> = added.map(|file| file.path.as_str()).collect();
    if !added.is_empty() {
        let listed = git::run(Some(repo), &["ls-files", "-z"])?;
        if let Some(path) = listed.split('\0').find(|path| added.contains(path)) {
            let path = [("path", path.to_owned().into())];
            return Err(crate::i18n::message("generators-announced", &path));
        }
    }
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let index = git::bundle_git_path(&folder.path().join("index"))?;
    let run = |args: &[&str]| git::run_with_index(repo, &index, args);
    run(&["read-tree", &key.tree])?;
    let (gone, put): (Vec<&GeneratedFile>, _) = files.iter().partition(|file| file.change == 'D');
    // First, as a file may be where one of these had its folder.
    for paths in chunks(paths(&gone)) {
        run(&[&["update-index", "--force-remove", "--"], &paths[..]].concat())?;
    }
    let source = format!("--source={generated}");
    for paths in chunks(paths(&put)) {
        let restore = [LITERAL_PATHS, "restore", "--staged", &source, "--"];
        run(&[&restore, &paths[..]].concat())?;
    }
    Ok(Some(run(&["write-tree"])?.trim().to_owned()))
}

fn paths<'a>(files: &'a [&GeneratedFile]) -> impl Iterator<Item = &'a str> {
    files.iter().map(|file| file.path.as_str())
}

/// Parts of `paths` that each fit on one command line.
fn chunks<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<Vec<&'a str>> {
    let mut chunks: Vec<Vec<&str>> = Vec::new();
    let mut room = 0;
    for path in paths {
        let size = path.len() + 3;
        if size > room || chunks.is_empty() {
            chunks.push(Vec::new());
            room = PATHS_PER_COMMAND;
        }
        room = room.saturating_sub(size);
        if let Some(chunk) = chunks.last_mut() {
            chunk.push(path);
        }
    }
    chunks
}
