//! A repository's generators, committed in [`FILE`], as an index holds them. Anyone who can
//! open a pull request writes them, so what the user allows to run is a [`Definitions::digest`]:
//! the file's exact text and the repository's own scripts it runs. Nothing here runs anything.

use crate::git;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Where a repository keeps its generators, relative to its folder.
pub(crate) const FILE: &str = ".gitcraft/generators.json";
/// A larger file isn't read: no list of generators is that long.
const MAX_BYTES: usize = 256 * 1024;
const MAX_GENERATORS: usize = 50;
/// The extensions of files taken for programs when a command names them.
const SCRIPTS: [&str; 16] = [
    "bash", "bat", "cjs", "cmd", "fish", "js", "lua", "mjs", "mts", "php", "pl", "ps1", "py", "rb",
    "sh", "ts",
];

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
    let covered = covered(&generators, &index)?;
    Ok(Some(Definitions {
        digest: digest(&text, &covered, &index),
        generators,
        covered: covered.into_iter().collect(),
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
    if generators.len() > MAX_GENERATORS {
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
        if let Some(text) = shown.iter().find(|text| text.chars().any(hidden)) {
            let text: String = text.escape_debug().collect();
            return Err(invalid(&called, "generators-hidden", &text));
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

/// A character that shows as nothing, or changes how those around it show.
fn hidden(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t')
        || matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}')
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
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The repository's files the consent covers: the scripts listed, and the programs the commands
/// name. Not what is only read (a schema changes all the time), nor what the generators write.
fn covered(generators: &[Generator], index: &Index) -> Result<BTreeSet<String>, String> {
    let mut covered = BTreeSet::new();
    let mut words = BTreeSet::new();
    for g in generators {
        for script in &g.scripts {
            let mut files = index.keys().filter(|p| within(p, script)).peekable();
            if files.peek().is_none() {
                return Err(invalid(&g.name, "generators-script-missing", script));
            }
            covered.extend(files.cloned());
        }
        let commands = [Some(&g.command), g.tool.as_ref().map(|t| &t.check)];
        words.extend(commands.into_iter().flatten().flat_map(|c| named(c)));
    }
    let outputs: Vec<&String> = generators.iter().flat_map(|g| &g.outputs).collect();
    let programs = index.iter().filter(|(path, (mode, _))| {
        program(path, mode) && !outputs.iter().any(|output| within(path, output))
    });
    for (path, _) in programs {
        // Whatever folder the command changes to first, and in whatever letter case a
        // filesystem finds it.
        let folded = path.to_lowercase();
        let ends = folded.match_indices('/').map(|(at, _)| &folded[at + 1..]);
        if std::iter::once(folded.as_str())
            .chain(ends)
            .any(|end| words.contains(end))
        {
            covered.insert(path.clone());
        }
    }
    Ok(covered)
}

/// The words of `command` as paths to look for, in lower case and without leading `./` or `../`.
fn named(command: &str) -> Vec<String> {
    command
        .split(|c: char| c.is_whitespace() || "'\"`;|&()<>{}=$,".contains(c))
        .map(|word| {
            let word = word.replace('\\', "/").to_lowercase();
            let names: Vec<&str> = word.split('/').collect();
            let after = names
                .iter()
                .rposition(|n| *n == "..")
                .map_or(0, |at| at + 1);
            let names = names[after..].iter().filter(|n| !matches!(**n, "" | "."));
            names.copied().collect::<Vec<_>>().join("/")
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// Whether a file a command names is taken for something it runs: executable, or with a
/// script's extension or none.
fn program(path: &str, mode: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    mode == "100755"
        || name
            .rsplit_once('.')
            .is_none_or(|(_, end)| SCRIPTS.contains(&end.to_ascii_lowercase().as_str()))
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
