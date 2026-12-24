//! The paths a shell command names, and which of them it runs.

use std::collections::BTreeSet;

/// What runs the file or folder named after it, or a command.
const RUNNERS: [&str; 50] = [
    "!",
    ".",
    "ash",
    "bash",
    "bun",
    "call",
    "cmd",
    "command",
    "dash",
    "deno",
    "do",
    "dotnet",
    "else",
    "env",
    "eval",
    "exec",
    "fish",
    "go",
    "if",
    "java",
    "ksh",
    "lua",
    "nice",
    "node",
    "nodejs",
    "nohup",
    "npx",
    "nu",
    "perl",
    "php",
    "pnpm",
    "powershell",
    "pwsh",
    "py",
    "ruby",
    "run",
    "sh",
    "source",
    "start",
    "sudo",
    "then",
    "time",
    "ts-node",
    "tsx",
    "until",
    "uv",
    "while",
    "xargs",
    "yarn",
    "zsh",
];

/// Paths in lower case, without leading `./` or `../`.
#[derive(Default)]
pub(super) struct Named {
    /// Every path named, and those of them that are run.
    pub words: BTreeSet<String>,
    pub run: BTreeSet<String>,
    /// A command runs the repository's own folder.
    pub root: bool,
    /// Folders run as a program, or whose files are by a wildcard.
    folders: BTreeSet<String>,
    /// Where the command last changed to.
    at: Option<String>,
}

/// What the next word is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    /// The first of a command.
    Command,
    /// What a runner runs.
    Run,
    /// Where `cd` goes.
    Folder,
    Argument,
}

/// Whether one of `words` can mean `path`: whatever folder the command changes to first, and
/// whatever folder the word itself starts from (`$PWD/tools/gen.sh`).
pub(super) fn names(words: &BTreeSet<String>, path: &str) -> bool {
    let below = path.match_indices('/').map(|(at, _)| &path[at + 1..]);
    std::iter::once(path)
        .chain(below)
        .any(|end| words.contains(end))
        || ends_with(words, path)
}

fn ends_with(words: &BTreeSet<String>, path: &str) -> bool {
    words
        .iter()
        .any(|word| word.strip_suffix(path).is_some_and(|w| w.ends_with('/')))
}

impl Named {
    /// Takes in what `command` names: once split at every quote, as for a command inside one
    /// (`sh -c '…'`), and once as a shell reads quotes and escapes.
    pub fn read(&mut self, command: &str) {
        self.words_of(command, false);
        self.words_of(command, true);
    }

    fn words_of(&mut self, command: &str, quoting: bool) {
        self.at = None;
        let mut word = String::new();
        let mut next = Next::Command;
        let mut quote = None;
        let mut chars = command.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '$' {
                // What a variable holds isn't known: it stands for anything.
                while chars
                    .next_if(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .is_some()
                {}
                word.push('*');
            } else if quoting && quote == Some(c) {
                quote = None;
            } else if quoting && quote.is_none() && matches!(c, '\'' | '"') {
                quote = Some(c);
            } else if quoting && quote.is_some() {
                word.push(c);
            } else if quoting && c == '\\' {
                word.extend(chars.next());
            } else if c.is_whitespace() || "'\"`;|&()<>{}=,:%".contains(c) {
                next = self.word(&word, next);
                word.clear();
                if "\n`;|&(".contains(c) {
                    next = Next::Command;
                }
            } else {
                word.push(c);
            }
        }
        self.word(&word, next);
    }

    /// Takes in one word: what the one after it is.
    fn word(&mut self, word: &str, is: Next) -> Next {
        if word.is_empty() {
            return is;
        }
        if let Some(option) = word.strip_prefix('-') {
            // `-r./hook.js`, `-Iproto`: a path may be attached.
            let value: String = option.trim_start_matches('-').chars().skip(1).collect();
            self.path(&value, false);
            return is;
        }
        let run = matches!(is, Next::Command | Next::Run);
        let path = self.path(word, run);
        if is == Next::Folder {
            self.at = Some(path);
            return Next::Argument;
        }
        if word == "." && is == Next::Run {
            match &self.at {
                Some(at) => self.folders.extend([at.clone()]),
                None => self.root = true,
            }
        }
        let name = path.rsplit('/').next().unwrap_or_default();
        let name = if word == "." { "." } else { name };
        let name = name.strip_suffix(".exe").unwrap_or(name);
        if run && matches!(name, "cd" | "chdir" | "pushd") {
            Next::Folder
        } else if RUNNERS.contains(&name) || name.starts_with("python") {
            Next::Run
        } else {
            Next::Argument
        }
    }

    /// Takes in `word` as a path: it, without what isn't known at its start.
    fn path(&mut self, word: &str, run: bool) -> String {
        let word = word.replace('\\', "/").to_lowercase();
        let wild = |part: &str| part.contains(['*', '?', '[']);
        let parts: Vec<&str> = word.split('/').collect();
        let after = parts
            .iter()
            .rposition(|part| *part == "..")
            .map_or(0, |at| at + 1);
        let mut parts: Vec<&str> = (parts[after..].iter().copied())
            .filter(|part| !matches!(*part, "" | "." | "..."))
            .collect();
        parts.drain(..parts.iter().take_while(|part| wild(part)).count());
        let known = parts.iter().take_while(|part| !wild(part)).count();
        let folder = parts[..known].join("/");
        let path = parts.join("/");
        if folder.is_empty() {
            return path;
        }
        let mut all = vec![folder.clone()];
        // As a folder it could be anywhere, so only where the command is by then.
        all.extend(self.at.iter().map(|at| format!("{at}/{folder}")));
        if run {
            self.folders.extend(all.iter().cloned());
            if known == parts.len() {
                self.run.insert(path.clone());
                // `python -m tools.gen`
                self.run.insert(path.replace('.', "/"));
                self.folders.insert(path.replace('.', "/"));
            }
        }
        self.words.extend(all);
        path
    }

    /// Whether `path` is in a folder that is run.
    pub fn runs_in(&self, path: &str) -> bool {
        path.match_indices('/')
            .any(|(at, _)| is_folder(&self.folders, &path[..at]))
    }

    /// Whether the folder `path` is named.
    pub fn folder(&self, path: &str) -> bool {
        is_folder(&self.words, path)
    }
}

/// Whether one of `words` can mean the folder `path`. A single name is only the folder of that
/// name at the root: `src` or `build` are too common to mean each one.
fn is_folder(words: &BTreeSet<String>, path: &str) -> bool {
    words.contains(path)
        || path
            .match_indices('/')
            .any(|(at, _)| path[at + 1..].contains('/') && words.contains(&path[at + 1..]))
        || (path.contains('/') && ends_with(words, path))
}
