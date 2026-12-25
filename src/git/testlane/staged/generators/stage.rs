//! The patch that takes generated files into the index. `git apply --cached` refuses all of it
//! when one file isn't as the patch has it from, whoever staged it and whatever it is by now, so
//! neither staging nor taking it back changes what someone else staged. Only if a file was made a
//! program meanwhile, or no longer is one, git goes on and leaves it so.

use super::{GeneratedFile, StagedKey, generators_current};
use crate::git;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::path::Path;

/// The patch from the staged tree to `files` as the tree `generated` has them; none when what is
/// staged is no longer what `key` was taken of. It names contents by their hashes only: the
/// repository has them all.
pub(crate) fn patch_of_generated(
    repo: &Path,
    allowed: &str,
    (key, generated): (&StagedKey, &str),
    files: &[GeneratedFile],
) -> Result<Option<String>, String> {
    if !generators_current(repo, allowed, key) {
        return Ok(None);
    }
    room_for(repo, files)?;
    let raw = git::run(
        Some(repo),
        &[
            "diff-tree",
            "-r",
            "-z",
            "--raw",
            "--no-renames",
            "--no-abbrev",
            &key.tree,
            generated,
        ],
    )?;
    let mut fields = raw.split('\0');
    let mut changes = HashMap::new();
    while let (Some(entry), Some(path)) = (fields.next(), fields.next()) {
        changes.insert(path, entry);
    }
    let mut patch = String::new();
    for file in files {
        (changes.get(file.path.as_str()))
            .and_then(|entry| part(entry, &file.path))
            .map(|part| patch.push_str(&part))
            .ok_or_else(|| crate::i18n::text("staged-paths"))?;
    }
    Ok(Some(patch))
}

/// Refuses added files whose place in the index is taken, as git can't tell why.
fn room_for(repo: &Path, files: &[GeneratedFile]) -> Result<(), String> {
    let having = |change: char| {
        let files = files.iter().filter(move |file| file.change == change);
        files.map(|file| file.path.as_str())
    };
    let added: BTreeSet<&str> = having('A').collect();
    if added.is_empty() {
        return Ok(());
    }
    let removed: BTreeSet<&str> = having('D').collect();
    let listed = git::run(Some(repo), &["ls-files", "-z"])?;
    let left = listed.split('\0').filter(|path| !removed.contains(path));
    for path in left.filter(|path| !path.is_empty()) {
        // The staged tree has none of the added ones, so the index has this one without its
        // contents (`git add -N`): git would replace that, but not put it back.
        if added.contains(path) {
            let path = [("path", path.to_owned().into())];
            return Err(crate::i18n::message("generators-announced", &path));
        }
        let mut folders = path.match_indices('/').map(|(at, _)| &path[..at]);
        let above = folders.find(|folder| added.contains(folder));
        let folder = format!("{path}/");
        let below = || added.range(folder.as_str()..).next().copied();
        let below = || below().filter(|added| added.starts_with(&folder));
        if let Some(added) = above.or_else(below) {
            return Err(crate::i18n::message(
                "generators-in-the-way",
                &[
                    ("path", path.to_owned().into()),
                    ("added", added.to_owned().into()),
                ],
            ));
        }
    }
    Ok(())
}

/// The part of a patch for one row of `diff-tree --raw`:
/// `:<old mode> <new mode> <old blob> <new blob> <status>`.
fn part(entry: &str, path: &str) -> Option<String> {
    let columns: Vec<&str> = entry.strip_prefix(':')?.split(' ').collect();
    let [old, new, from, to, status] = columns[..] else {
        return None;
    };
    let none = "0".repeat(from.len());
    let (ours, theirs) = (quoted("a/", path), quoted("b/", path));
    let mut text = String::new();
    let mut add = |modes: &str, from: &str, to: &str| {
        // Said to be binary, git compares and takes whole contents, by their hashes.
        write!(
            text,
            "diff --git {ours} {theirs}\n{modes}index {from}..{to}\n\
             Binary files {ours} and {theirs} differ\n"
        )
        .ok()
    };
    let (gone, made) = (
        format!("deleted file mode {old}\n"),
        format!("new file mode {new}\n"),
    );
    match status {
        "A" => add(&made, &none, to)?,
        "D" => add(&gone, from, &none)?,
        // A file for a link, or the other way round.
        "T" => {
            add(&gone, from, &none)?;
            add(&made, &none, to)?;
        }
        _ if old == new => add("", from, to)?,
        _ => add(&format!("old mode {old}\nnew mode {new}\n"), from, to)?,
    }
    Some(text)
}

/// A name as patches have it.
fn quoted(side: &str, path: &str) -> String {
    let mut name = format!("\"{side}");
    for c in path.chars() {
        match c {
            '"' | '\\' => name.extend(['\\', c]),
            c if c.is_ascii_control() => name.push_str(&format!("\\{:03o}", u32::from(c))),
            c => name.push(c),
        }
    }
    name.push('"');
    name
}
