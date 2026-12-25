//! A repository's generators, committed in [`FILE`], as an index holds them. Anyone who can
//! open a pull request writes them, so what the user allows to run is a [`Definitions::digest`]:
//! the file's exact text and the repository's own scripts it runs. Nothing here runs anything.

mod covered;

use crate::git;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Where a repository keeps its generators, relative to its folder.
pub(crate) const FILE: &str = ".gitcraft/generators.json";
/// A larger file isn't read: no list of generators is that long.
const MAX_BYTES: usize = 64 * 1024;
const MAX_GENERATORS: usize = 50;
/// Outputs and scripts, of all generators together.
const MAX_PATHS: usize = 500;
/// A command, or a generator's outputs together: Windows takes 32 KiB on a command line.
const MAX_TEXT: usize = 12 * 1024;

/// The tool a generator needs, pinned to a version.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tool {
    /// Prints the version, e.g. `protoc --version`.
    pub check: String,
    /// What it must print, e.g. `25.1`.
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Generator {
    pub name: String,
    pub command: String,
    /// The files and folders it writes: what is compared with the staged ones.
    pub outputs: Vec<String>,
    #[serde(default)]
    pub tool: Option<Tool>,
    /// Files and folders of the repository it runs that its command doesn't name.
    #[serde(default)]
    pub scripts: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contents {
    generators: Vec<Generator>,
}

/// The definitions an index holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Definitions {
    /// What a consent is given for, in hex.
    pub digest: String,
    pub generators: Vec<Generator>,
    /// The repository's scripts the consent covers too.
    pub covered: Vec<String>,
    /// Files its commands name that the consent doesn't cover: taken for data or outputs.
    pub open: Vec<String>,
}

/// `(mode, blob)` of every stage-0 entry.
type Index = BTreeMap<String, (String, String)>;

fn say(key: &'static str) -> String {
    crate::i18n::text(key).to_owned()
}

fn invalid(name: &str, key: &'static str, what: &str) -> String {
    crate::i18n::message(
        "generators-invalid",
        &[
            ("name", name.to_owned().into()),
            (
                "problem",
                crate::i18n::message(key, &[("what", what.to_owned().into())]).into(),
            ),
        ],
    )
}

/// The definitions in the index of the worktree at `dir`; none when none are staged. The user's
/// repository and a snapshot of its index are read alike, so their digests compare.
pub(crate) fn read(dir: &Path) -> Result<Option<Definitions>, String> {
    let index = index(dir)?;
    let Some((mode, blob)) = index.get(FILE) else {
        return Ok(None);
    };
    if !matches!(mode.as_str(), "100644" | "100755") {
        return Err(say("generators-not-a-file"));
    }
    let text =
        git::command::run_inert_objects(dir, &["cat-file", "blob", blob], None, MAX_BYTES, &[0])
            .map_err(|e| unreadable(&e))?;
    let text = String::from_utf8(text).map_err(|e| unreadable(&e.to_string()))?;
    let generators = parse(&text)?;
    for g in &generators {
        for output in &g.outputs {
            // Writing it would drop the file, which is none of the outputs.
            let above = output.match_indices('/').map(|(at, _)| &output[..at]);
            if let Some(file) = above.into_iter().find(|a| index.contains_key(*a)) {
                return Err(invalid(&g.name, "generators-below-file", file));
            }
        }
    }
    let covered = covered::covered(&generators, &index)?;
    Ok(Some(Definitions {
        digest: digest(&text, &covered.files, &index),
        generators,
        covered: covered.files.into_iter().collect(),
        open: covered.open.into_iter().collect(),
    }))
}

fn unreadable(error: &str) -> String {
    crate::i18n::message("generators-unreadable", &[("error", error.into())])
}

fn index(dir: &Path) -> Result<Index, String> {
    let raw = git::run_bytes(Some(dir), &["ls-files", "--stage", "-z"])?;
    let mut index = Index::new();
    // A name that isn't UTF-8 can't be one the definitions mean (and the snapshot refuses it).
    for row in raw.split(|b| *b == 0) {
        let Some((entry, path)) = std::str::from_utf8(row)
            .ok()
            .and_then(|row| row.split_once('\t'))
        else {
            continue;
        };
        if let [mode, blob, "0"] = entry.split(' ').collect::<Vec<_>>()[..] {
            index.insert(path.to_owned(), (mode.to_owned(), blob.to_owned()));
        }
    }
    Ok(index)
}

pub(super) fn parse(text: &str) -> Result<Vec<Generator>, String> {
    let contents: Contents = serde_json::from_str(text).map_err(|e| unreadable(&e.to_string()))?;
    let mut generators = contents.generators;
    if generators.is_empty() {
        return Err(say("generators-empty"));
    }
    let paths: usize = (generators.iter())
        .map(|g| g.outputs.len() + g.scripts.len())
        .sum();
    if generators.len() > MAX_GENERATORS || paths > MAX_PATHS {
        return Err(say("generators-too-many"));
    }
    let mut written: Vec<String> = Vec::new();
    for (i, g) in generators.iter_mut().enumerate() {
        g.name = g.name.trim().to_owned();
        let called = if g.name.is_empty() {
            format!("#{}", i + 1)
        } else {
            g.name.clone()
        };
        let mut shown = vec![&g.name, &g.command];
        shown.extend(g.tool.iter().flat_map(|t| [&t.check, &t.version]));
        if shown.iter().any(|text| text.trim().is_empty()) || g.outputs.is_empty() {
            return Err(invalid(&called, "generators-incomplete", ""));
        }
        // What is allowed is what was read: nothing in it may be invisible or reorder it.
        let one_line = [Some(&g.name), g.tool.as_ref().map(|tool| &tool.version)];
        let mut one_line = one_line.into_iter().flatten();
        let bad = one_line
            .find(|text| text.chars().any(hidden))
            .or_else(|| shown.into_iter().find(|text| hides(text)));
        if let Some(text) = bad {
            let text: String = text.escape_debug().collect();
            return Err(invalid(&called, "generators-hidden", &text));
        }
        let commands = [Some(&g.command), g.tool.as_ref().map(|tool| &tool.check)];
        let outputs: usize = g.outputs.iter().map(|path| path.len() + 3).sum();
        let mut lengths = commands.into_iter().flatten().map(String::len);
        if outputs > MAX_TEXT || lengths.any(|length| length > MAX_TEXT) {
            return Err(invalid(&called, "generators-too-long", ""));
        }
        for path in g.outputs.iter_mut().chain(&mut g.scripts) {
            *path = inside(path).ok_or_else(|| invalid(&called, "generators-path", path))?;
        }
        for output in &g.outputs {
            // Two generators' reports of one file could not both be staged.
            if let Some(other) = written
                .iter()
                .find(|o| within(o, output) || within(output, o))
            {
                return Err(invalid(&called, "generators-overlap", other));
            }
            written.push(output.clone());
        }
    }
    Ok(generators)
}

/// Whether a command, which may have several lines, has a character that misleads.
fn hides(command: &str) -> bool {
    command
        .chars()
        .any(|c| !matches!(c, '\n' | '\t') && hidden(c))
}

/// A character that shows as nothing or as another kind of space, or changes how those around
/// it show.
fn hidden(c: char) -> bool {
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// `path` relative to the root, `/` between names; none when it leaves the repository, is all of
/// it or reaches into Git's own folder.
fn inside(path: &str) -> Option<String> {
    let path = path.trim();
    if path.starts_with('/') || path.contains(['\\', ':']) || path.chars().any(hidden) {
        return None;
    }
    let names: Vec<&str> = path
        .split('/')
        .filter(|n| !n.is_empty() && *n != ".")
        .collect();
    let bad = |n: &&str| *n == ".." || n.eq_ignore_ascii_case(".git");
    (!names.is_empty() && !names.iter().any(bad)).then(|| names.join("/"))
}

/// Whether `path` is `folder` or in it.
pub(super) fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn digest(text: &str, covered: &BTreeSet<String>, index: &Index) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"gitcraft/generators-v1\0");
    hash.update((text.len() as u64).to_le_bytes());
    hash.update(text.as_bytes());
    for path in covered {
        let (mode, blob) = index.get(path).cloned().unwrap_or_default();
        hash.update(format!("{path}\0{mode}\0{blob}\0").as_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
