//! The paths a shell command names, and which of them it runs.

use super::operands::takes_operand;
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

/// The files in which a build tool finds the commands it runs, in the folder it is started in.
const BUILDS: [(&[&str], &[&str]); 11] = [
    (&["make", "gmake", "nmake"], &["makefile", "gnumakefile"]),
    (&["npm", "pnpm", "yarn", "bun"], &["package.json"]),
    (&["just"], &["justfile", ".justfile"]),
    (&["task"], &["taskfile.yml", "taskfile.yaml"]),
    (&["rake"], &["rakefile"]),
    (
        &["gradle", "gradlew"],
        &[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ],
    ),
    (&["mvn", "mvnw"], &["pom.xml"]),
    (&["cmake"], &["cmakelists.txt"]),
    (&["cargo"], &["cargo.toml", "build.rs"]),
    (&["deno"], &["deno.json", "deno.jsonc"]),
    (&["buf"], &["buf.gen.yaml", "buf.yaml"]),
];

/// Paths in lower case, without leading `./` or `../`.
#[derive(Default)]
pub(super) struct Named {
    /// Every path named, and those of them that are run.
    pub words: Words,
    pub run: Words,
    /// What is run and could lack its extension.
    pub stems: Words,
    /// A command may run, or name by a wildcard, what is in the repository's own folder.
    pub root: bool,
    /// The names of all words, as tools are called. `nice -n 5 make`, `CC=x make`: which of them
    /// is run can't be told for certain, and a build file covered too many does no harm.
    tools: BTreeSet<String>,
    /// Folders run as a program, or whose files are by a wildcard.
    folders: Words,
    /// Where the command last changed to.
    at: Option<String>,
    /// It may be somewhere else by now, as after `cd ..` or a subshell.
    lost: bool,
    /// What runs the next word, and whether that belongs to an option of it instead.
    runner: String,
    operand: bool,
}

/// No longer path is looked for: a snapshot takes none of over 240 characters. It bounds what a
/// command made of many short folders takes to read.
const MAX_PATH: usize = 720;
/// Commands are read inside the quotes of others this many times.
const MAX_QUOTED: usize = 8;
/// Stands for a variable's value in a word.
const UNKNOWN: char = '\0';

fn is_runner(name: &str) -> bool {
    let name = name.strip_suffix(".exe").unwrap_or(name);
    // `python3.12`, not `python/generate.sh`.
    let version = name.strip_prefix("python");
    RUNNERS.contains(&name)
        || version.is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// Whether a variable can have this name.
fn is_name(word: &str) -> bool {
    !word.starts_with(|c: char| c.is_ascii_digit())
        && !word.is_empty()
        && (word.chars()).all(|c| c.is_ascii_alphanumeric() || c == '_')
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

/// Paths as commands name them.
#[derive(Default)]
pub(super) struct Words {
    whole: BTreeSet<String>,
    /// What each is below its first folders: it may start above the repository
    /// (`$PWD/tools/gen.sh`).
    ends: BTreeSet<String>,
    /// The single names that followed a `..`: which folder those are in isn't known.
    anywhere: BTreeSet<String>,
}

impl Words {
    fn insert(&mut self, word: String) {
        let ends = below(&word).filter(|end| end.len() <= MAX_PATH);
        self.ends.extend(ends.map(str::to_owned));
        self.whole.insert(word);
    }

    /// Whether one of them can mean the file `path`, whatever folder the command changes to
    /// first.
    pub fn file(&self, path: &str) -> bool {
        self.whole.contains(path)
            || self.ends.contains(path)
            || below(path).any(|end| self.whole.contains(end))
    }

    /// Whether one of them can mean the folder `path`. A single name is only the folder of that
    /// name at the root: `src` or `build` are too common to mean each one.
    pub fn folder(&self, path: &str) -> bool {
        self.whole.contains(path)
            || (path.contains('/') && self.ends.contains(path))
            || below(path).any(|end| end.contains('/') && self.whole.contains(end))
            || (self.anywhere).contains(path.rsplit('/').next().unwrap_or(path))
    }
}

/// `path` without its first folder, without its first two, and so on.
fn below(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(at, _)| &path[at + 1..])
}

impl Named {
    /// Takes in what `command` names: once split at every quote, and once as a shell reads quotes
    /// and escapes. What is a word only by those may be a command itself (`sh -c '…'`), with
    /// quotes of its own.
    pub fn read(&mut self, command: &str) {
        self.words_of(command, false, Next::Command);
        let mut commands = vec![(command.to_owned(), Next::Command)];
        for _ in 0..MAX_QUOTED {
            for (command, next) in std::mem::take(&mut commands) {
                commands.extend(self.words_of(&command, true, next));
            }
        }
        self.root |= !commands.is_empty();
    }

    /// Takes in the words of `command`, the first of which is `next`. With `quoting` it returns
    /// those that a shell would split again, and what each is: always shorter than `command`.
    fn words_of(&mut self, command: &str, quoting: bool, next: Next) -> Vec<(String, Next)> {
        let splits = |c: char| quoting && (c.is_whitespace() || "'\"\\".contains(c));
        let mut again = Vec::new();
        self.at = None;
        self.lost = false;
        self.operand = false;
        let mut word = String::new();
        let mut next = next;
        let mut quote = None;
        let mut before = ' ';
        // Within the value of an assignment or an option: what comes after it.
        let mut value: Option<Next> = None;
        // The same, and what is next, around each substitution.
        let mut outer: Vec<(char, Option<Next>, Next)> = Vec::new();
        let mut chars = command.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '$' && !(quoting && quote == Some('\'')) {
                // What a variable holds isn't known: it stands for anything.
                while chars
                    .next_if(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .is_some()
                {}
                word.push(UNKNOWN);
            } else if quoting && quote == Some(c) {
                quote = None;
            } else if quoting && quote.is_none() && matches!(c, '\'' | '"') {
                quote = Some(c);
            } else if quoting && quote.is_some() {
                // Before these a double-quoted backslash only takes their meaning away.
                let escaped = (quote == Some('"') && c == '\\')
                    .then(|| chars.next_if(|c| "$`\"\\".contains(*c)))
                    .flatten();
                word.push(escaped.unwrap_or(c));
            } else if quoting && c == '\\' {
                word.extend(chars.next());
            } else if c.is_whitespace() || "'\"`;|&()<>{}=,:%".contains(c) {
                if word.contains(splits) {
                    again.push((word.clone(), next));
                }
                if c == '=' && value.is_none() && next != Next::Argument && is_name(&word) {
                    value = Some(next);
                    next = Next::Argument;
                } else {
                    let option = c == '=' && next == Next::Run && word.starts_with('-');
                    next = self.word(&word, next);
                    if option && value.is_none() {
                        // `--rcfile=x`: the option has its operand.
                        self.operand = false;
                        value = Some(next);
                        next = Next::Argument;
                    }
                }
                word.clear();
                if c.is_whitespace() && !before.is_whitespace() {
                    next = value.take().unwrap_or(next);
                    if std::mem::take(&mut self.operand) {
                        value = Some(next);
                    }
                }
                // `&>` and `>&` lead to a file, not to a command.
                let redirect = c == '&' && (before == '>' || chars.peek() == Some(&'>'));
                let opened = outer.last().map(|(by, ..)| *by);
                if (c == ')' && opened == Some('(')) || (c == '`' && opened == Some('`')) {
                    if let Some((_, around, then)) = outer.pop() {
                        (value, next) = (around, then);
                    }
                } else if "\n`;|&(".contains(c) && !redirect {
                    if matches!(c, '`' | '(') {
                        outer.push((c, value, next));
                    }
                    value = None;
                    next = Next::Command;
                }
                self.lost |= c == ')';
            } else {
                word.push(c);
            }
            before = c;
        }
        self.word(&word, next);
        // What it names then can't be told for certain.
        self.root |= self.lost;
        if word.contains(splits) {
            again.push((word, next));
        }
        again
    }

    /// Takes in one word: what the one after it is.
    fn word(&mut self, word: &str, is: Next) -> Next {
        if word.is_empty() {
            return is;
        }
        if is == Next::Folder && word == "-" {
            self.lost = true;
            return Next::Argument;
        }
        let option = word.strip_prefix('-');
        if let Some(option) = option.or(word.strip_prefix('+').filter(|_| is == Next::Run)) {
            self.operand = is == Next::Run && takes_operand(&self.runner, word);
            // `-r./hook.js`, `-Iproto`: a path may be attached.
            let value: String = option.trim_start_matches('-').chars().skip(1).collect();
            self.path(&value, false);
            // `-mtools.gen`
            self.path(&value.replace('.', "/"), false);
            return is;
        }
        let tool = word.rsplit(['/', '\\']).next().unwrap_or(word);
        let tool = tool.to_lowercase();
        let ends = [".exe", ".cmd", ".bat"];
        let end = ends.iter().find_map(|end| tool.strip_suffix(end));
        self.tools.insert(end.unwrap_or(&tool).to_owned());
        // The tool itself, not a file of the repository: `go`, but not `./run` or `node start`.
        if is == Next::Command && is_runner(word) {
            self.runner = word.to_owned();
            return Next::Run;
        }
        let run = matches!(is, Next::Command | Next::Run);
        let path = self.path(word, run);
        // A shell looks for a bare name (`make`) among the tools, and the `run` of `go run` is
        // hardly a script: files of such a name are only listed.
        if (is == Next::Run && !is_runner(word)) || (run && word.contains(['/', '\\'])) {
            // `python -m tools.gen`
            self.stems.insert(path.replace('.', "/"));
            self.stems.insert(path.clone());
        }
        if is == Next::Folder {
            let unknown = path.is_empty() || word.contains("..") || word.contains(UNKNOWN);
            self.lost |= unknown || word.starts_with('/');
            self.at = match self.at.take() {
                Some(at) if !self.lost && at.len() + path.len() < MAX_PATH => {
                    Some(format!("{at}/{path}"))
                }
                _ => Some(path).filter(|path| !path.is_empty()),
            };
            return Next::Argument;
        }
        let wildcard = path.is_empty() && word.contains(['*', '?', '[']);
        if wildcard || (is == Next::Run && path.is_empty() && word.starts_with('.')) {
            if let Some(at) = self.at.as_ref().filter(|_| run) {
                self.folders.insert(at.clone());
            }
            self.root |= self.at.is_none() || word.starts_with("..");
        }
        let name = path.rsplit('/').next().unwrap_or_default();
        let name = if word == "." { "." } else { name };
        self.lost |= run && name == "popd";
        if run && matches!(name, "cd" | "chdir" | "pushd") {
            Next::Folder
        } else if is_runner(name) {
            self.runner = name.to_owned();
            Next::Run
        } else {
            Next::Argument
        }
    }

    /// Takes in `word` as a path: it, without what isn't known at its start.
    fn path(&mut self, word: &str, run: bool) -> String {
        let word = word.replace('\\', "/").to_lowercase();
        // `@flags.txt`
        let word = word.trim_start_matches('@');
        let wild = |part: &str| part.contains(['*', '?', '[', UNKNOWN]);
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
        // As a folder it could be anywhere, so only where the command is by then.
        let below = self.at.as_ref().map(|at| format!("{at}/{folder}"));
        let below = below.filter(|path| path.len() <= MAX_PATH);
        if run {
            self.folders.insert(folder.clone());
            self.folders.whole.extend(below.clone());
            if known == parts.len() {
                self.run.insert(path.clone());
                self.folders.insert(path.replace('.', "/"));
            }
        }
        self.words.insert(folder.clone());
        self.words.whole.extend(below);
        if (after > 0 || self.lost) && known == 1 && !is_runner(word) {
            self.words.anywhere.insert(folder.clone());
            if run {
                self.folders.anywhere.insert(folder);
            }
        }
        path
    }

    /// Whether a build tool that is named finds its commands in `path`: at the root or in a folder
    /// that is named.
    pub fn builds(&self, path: &str) -> bool {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let makes = |tools: &[&str]| tools.iter().any(|tool| self.tools.contains(*tool));
        let found = (BUILDS.iter()).any(|(tools, files)| files.contains(&name) && makes(tools))
            || (name.ends_with(".mk") && makes(BUILDS[0].0));
        found && (folder.is_empty() || self.words.folder(folder))
    }

    /// Whether `path` is in a folder that is run.
    pub fn runs_in(&self, path: &str) -> bool {
        path.match_indices('/')
            .any(|(at, _)| self.folders.folder(&path[..at]))
    }
}
