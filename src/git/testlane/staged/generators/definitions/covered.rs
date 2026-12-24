//! Which of the repository's files a consent covers: the scripts listed, and what the commands
//! run. A file they only read (a schema changes all the time) or write isn't covered; those they
//! name are told to the user, as someone could have a command run one after all.

use super::{Generator, Index, invalid, within};
use std::collections::BTreeSet;

/// Extensions of files taken for data when a command names them without running them.
const DATA: [&str; 32] = [
    "avdl", "avsc", "capnp", "css", "csv", "fbs", "ftl", "g4", "gql", "graphql", "graphqls",
    "html", "idl", "json", "json5", "md", "mdx", "png", "po", "proto", "raml", "smithy", "sql",
    "svg", "thrift", "tsv", "txt", "webidl", "wsdl", "xsd", "yaml", "yml",
];
/// What runs the file or folder named after it.
const RUNNERS: [&str; 36] = [
    ".",
    "ash",
    "bash",
    "bun",
    "call",
    "cmd",
    "dash",
    "deno",
    "dotnet",
    "env",
    "exec",
    "fish",
    "go",
    "java",
    "ksh",
    "lua",
    "node",
    "nodejs",
    "npx",
    "nu",
    "perl",
    "php",
    "powershell",
    "pwsh",
    "py",
    "ruby",
    "run",
    "sh",
    "source",
    "start",
    "sudo",
    "time",
    "ts-node",
    "tsx",
    "uv",
    "zsh",
];

#[derive(Default)]
pub(super) struct Covered {
    pub files: BTreeSet<String>,
    /// The files the commands name that aren't covered.
    pub open: BTreeSet<String>,
}

/// The paths a set of commands names, in lower case and without leading `./` or `../`.
#[derive(Default)]
struct Named {
    /// Every path named, and those of them that are run.
    words: BTreeSet<String>,
    run: BTreeSet<String>,
    /// Folders run as a program, or whose files are by a wildcard.
    folders: BTreeSet<String>,
}

pub(super) fn covered(generators: &[Generator], index: &Index) -> Result<Covered, String> {
    let mut covered = Covered::default();
    let mut named = Named::default();
    for g in generators {
        for script in &g.scripts {
            let mut files = index.keys().filter(|p| within(p, script)).peekable();
            if files.peek().is_none() {
                return Err(invalid(&g.name, "generators-script-missing", script));
            }
            covered.files.extend(files.cloned());
        }
        named.read(&g.command);
        named.read(g.tool.as_ref().map_or("", |tool| &tool.check));
    }
    let outputs: Vec<&String> = generators.iter().flat_map(|g| &g.outputs).collect();
    for (path, (mode, _)) in index {
        // In whatever letter case a filesystem finds it.
        let folded = path.to_lowercase();
        let written = outputs.iter().any(|output| within(path, output));
        let program = mode == "100755" || !data(&folded);
        if names(&named.run, &folded)
            || (!written && program && (names(&named.words, &folded) || named.in_folder(&folded)))
        {
            covered.files.insert(path.clone());
        } else if names(&named.words, &folded) {
            covered.open.insert(path.clone());
        }
    }
    covered.open.retain(|path| !covered.files.contains(path));
    Ok(covered)
}

fn data(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .is_some_and(|(_, end)| DATA.contains(&end))
}

/// `path` and each path it is below some folder.
fn ends(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once(path).chain(path.match_indices('/').map(|(at, _)| &path[at + 1..]))
}

/// Whether one of `words` can mean `path`: whatever folder the command changes to first, and
/// whatever folder the word itself starts from (`$PWD/tools/gen.sh`).
fn names(words: &BTreeSet<String>, path: &str) -> bool {
    ends(path).any(|end| words.contains(end))
        || words
            .iter()
            .any(|word| word.strip_suffix(path).is_some_and(|w| w.ends_with('/')))
}

impl Named {
    fn read(&mut self, command: &str) {
        let mut word = String::new();
        // The first word of a command is run, and the one after a runner.
        let mut runs = true;
        let mut chars = command.chars().peekable();
        while let Some(c) = chars.next() {
            // A variable's value isn't known: `$TOOLS/gen.sh` is looked for as `gen.sh`.
            if c == '$' {
                while chars
                    .next_if(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .is_some()
                {}
            } else if c.is_whitespace() || "'\"`;|&()<>{}=,:%".contains(c) {
                runs = self.word(&word, runs) || "\n`;|&(".contains(c);
                word.clear();
            } else {
                word.push(c);
            }
        }
        self.word(&word, runs);
    }

    /// Takes in one word, `run` or not: whether the next one is run.
    fn word(&mut self, word: &str, run: bool) -> bool {
        if word.is_empty() || word.starts_with('-') {
            return run;
        }
        let word = word.replace('\\', "/").to_lowercase();
        let parts: Vec<&str> = word.split('/').collect();
        let after = parts
            .iter()
            .rposition(|part| *part == "..")
            .map_or(0, |at| at + 1);
        let parts: Vec<&str> = parts[after..]
            .iter()
            .copied()
            .filter(|part| !matches!(*part, "" | "." | "..."))
            .collect();
        let wild = parts.iter().position(|part| part.contains(['*', '?', '[']));
        let path = parts.join("/");
        if !path.is_empty() {
            if run && word.contains('/') {
                let folder = parts[..wild.unwrap_or(parts.len())].join("/");
                self.folders.extend((!folder.is_empty()).then_some(folder));
            }
            if run {
                self.run.insert(path.clone());
            }
            self.words.insert(path);
        }
        let name = parts.last().copied().unwrap_or(&word);
        let name = name.strip_suffix(".exe").unwrap_or(name);
        RUNNERS.contains(&name) || name.starts_with("python")
    }

    fn in_folder(&self, path: &str) -> bool {
        self.folders.iter().any(|folder| {
            path.match_indices(folder.as_str()).any(|(at, _)| {
                (at == 0 || path[..at].ends_with('/')) && path[at + folder.len()..].starts_with('/')
            })
        })
    }
}
