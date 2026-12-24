//! Which names a change defines and which it uses, read from its lines alone: a definition by
//! the word before the name (`fn`, `def`, `class`, `func`…) or by the look of a C-like
//! function's header. No parsing, so what it finds is a hint: a name that is spelled the same.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::insights::impact::scan::mask;
use crate::insights::transform::diff::Hunk;

/// Shorter names (`i`, `id`, `ok`) say nothing, nor do longer ones, which nobody wrote.
const NAME: std::ops::RangeInclusive<usize> = 3..=200;
/// A longer line was made by a program (a minified script) and isn't read.
const MAX_LINE: usize = 2000;

/// Files whose text is prose or data, where a word after `class` or `type` defines nothing.
const NOT_CODE: [&str; 14] = [
    "md", "markdown", "txt", "rst", "adoc", "lock", "json", "svg", "csv", "tsv", "html", "xml",
    "yml", "yaml",
];

/// Words that a definition's name follows.
const DEFINES: [&str; 17] = [
    "fn",
    "def",
    "function",
    "fun",
    "func",
    "class",
    "struct",
    "enum",
    "trait",
    "interface",
    "type",
    "mod",
    "module",
    "namespace",
    "union",
    "protocol",
    "macro_rules",
];

/// Words a name follows when `:` or `=` comes after it (`const LIMIT: u32`, `static X = 1`).
const BINDS: [&str; 5] = ["const", "static", "let", "var", "val"];

/// Words that aren't a type, so that `return helper(x)` isn't read as a header of `helper`.
const NOT_TYPES: [&str; 28] = [
    "return", "new", "else", "await", "throw", "case", "in", "and", "or", "not", "if", "while",
    "for", "foreach", "switch", "match", "typeof", "sizeof", "delete", "yield", "do", "goto", "is",
    "as", "when", "unless", "elif", "where",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok<'a> {
    Word(&'a str),
    Mark(char),
}

fn tokens(line: &str) -> Vec<Tok<'_>> {
    let word = |c: char| c == '_' || c.is_alphanumeric();
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if word(c) {
            let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
            out.push(Tok::Word(&rest[..end]));
            rest = &rest[end..];
        } else {
            if !c.is_whitespace() {
                out.push(Tok::Mark(c));
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn is_name(word: &str) -> bool {
    NAME.contains(&word.chars().count()) && !word.starts_with(|c: char| c.is_ascii_digit())
}

/// The names the code line `line` defines.
pub(super) fn definitions(line: &str) -> BTreeSet<&str> {
    let toks = tokens(line);
    let top = !line.starts_with(char::is_whitespace);
    let mut found = BTreeSet::new();
    for (i, tok) in toks.iter().enumerate() {
        let Tok::Word(word) = *tok else {
            continue;
        };
        if DEFINES.contains(&word) {
            found.extend(named_after(&toks, i));
        } else if word == "define" && i == 1 && toks[0] == Tok::Mark('#') {
            found.extend(word_at(&toks, 2));
        } else if BINDS.contains(&word)
            && (top || matches!(word, "const" | "static"))
            && matches!(toks.get(i + 2), Some(Tok::Mark(':' | '=')))
        {
            found.extend(word_at(&toks, i + 1));
        }
    }
    found.extend(c_like(line, &toks));
    found.retain(|name| is_name(name) && !DEFINES.contains(name) && !BINDS.contains(name));
    found
}

fn word_at<'a>(toks: &[Tok<'a>], i: usize) -> Option<&'a str> {
    match toks.get(i) {
        Some(Tok::Word(w)) => Some(w),
        _ => None,
    }
}

/// The name defined by the keyword at `i`: past a Go method's receiver, Ruby's `self.` and the
/// `!` of `macro_rules!`.
fn named_after<'a>(toks: &[Tok<'a>], i: usize) -> Option<&'a str> {
    let mut at = i + 1;
    if toks.get(at) == Some(&Tok::Mark('(')) && toks[i] == Tok::Word("func") {
        at += toks[at..].iter().position(|t| *t == Tok::Mark(')'))? + 1;
    }
    if toks.get(at) == Some(&Tok::Mark('!')) {
        at += 1;
    }
    if toks.get(at) == Some(&Tok::Word("self")) && toks.get(at + 1) == Some(&Tok::Mark('.')) {
        at += 2;
    }
    word_at(toks, at)
}

/// The function whose header `line` looks like: `public int Count(string s) {`,
/// `static void run(void)`, `Task<int> Load() => …`.
fn c_like<'a>(line: &str, toks: &[Tok<'a>]) -> Option<&'a str> {
    if line.trim_end().ends_with(';') && !line.contains("=>") {
        return None;
    }
    let first = word_at(toks, 0)?;
    let open = toks.iter().position(|t| *t == Tok::Mark('('))?;
    let before = toks.get(..open.checked_sub(1)?)?;
    if NOT_TYPES.contains(&first)
        || before
            .iter()
            .any(|t| matches!(t, Tok::Mark('.' | '=' | '{' | '+' | '|' | '!' | '-' | '/')))
    {
        return None;
    }
    let typed = match before.last()? {
        Tok::Word(w) => !NOT_TYPES.contains(w),
        Tok::Mark('>') => before.contains(&Tok::Mark('<')),
        Tok::Mark(c) => matches!(c, '*' | '&' | ']' | '?'),
    };
    typed.then(|| word_at(toks, open - 1)).flatten()
}

fn is_code(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    !NOT_CODE.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// A name, and the file and line it is at.
type Places = BTreeMap<String, (String, u32)>;

/// Names, each with a file it is in.
type InFiles = BTreeSet<(String, String)>;

/// What a change's lines say of names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Names {
    /// Those it defines anew; one it only moves or edits the definition of isn't here.
    pub added: Places,
    /// Every definition it adds and removes.
    defined: InFiles,
    removed: InFiles,
    /// Those its added lines use and it doesn't define, where they are first used.
    pub used: Places,
}

/// Whether the hunk is of a submodule: its commit is said as a line of text.
fn is_submodule(hunk: &Hunk) -> bool {
    let mut lines = hunk.added.iter().chain(&hunk.removed);
    lines.all(|line| {
        let commit = line.strip_prefix("Subproject commit ");
        commit.is_some_and(|c| c.bytes().all(|b| b.is_ascii_hexdigit()))
    })
}

/// The lines as one text, comments and strings blanked.
fn text_of(lines: &[String]) -> String {
    let read = |line: &String| if line.len() > MAX_LINE { "" } else { line }.to_owned();
    mask(&lines.iter().map(read).collect::<Vec<_>>().join("\n"))
}

/// Reads the names off a change's hunks.
pub(super) fn read(hunks: &[Hunk]) -> Names {
    let mut names = Names::default();
    let code = |h: &&Hunk| is_code(&h.path) && !is_submodule(h);
    for hunk in hunks.iter().filter(code) {
        for (n, line) in text_of(&hunk.added).lines().enumerate() {
            let at = || (hunk.path.clone(), hunk.new_start + n as u32);
            for name in definitions(line) {
                names.added.entry(name.to_owned()).or_insert_with(at);
                names.defined.insert((name.to_owned(), hunk.path.clone()));
            }
            for tok in tokens(line) {
                if let Tok::Word(word) = tok
                    && is_name(word)
                    && !names.used.contains_key(word)
                {
                    names.used.insert(word.to_owned(), at());
                }
            }
        }
        for line in text_of(&hunk.removed).lines() {
            let before = |name: &str| (name.to_owned(), hunk.old_path.clone());
            names
                .removed
                .extend(definitions(line).into_iter().map(before));
        }
    }
    names.used.retain(|name, _| !names.added.contains_key(name));
    let moved: BTreeSet<&String> = names.removed.iter().map(|(name, _)| name).collect();
    names.added.retain(|name, _| !moved.contains(name));
    names
}

/// Which of `changes` (oldest first, each with a number) introduced each name that is still
/// defined after them all.
pub(super) fn definers<'a>(
    changes: impl IntoIterator<Item = (usize, &'a Names)>,
) -> HashMap<&'a str, usize> {
    // The files a name is defined in, each with the change it is there by.
    let mut found: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for (i, names) in changes {
        let mut moved: HashMap<&str, usize> = HashMap::new();
        for (name, file) in &names.removed {
            let files = found.get_mut(name.as_str());
            if let Some(by) = files.and_then(|files| files.remove(file.as_str())) {
                let first = moved.entry(name).or_insert(by);
                *first = by.min(*first);
            }
        }
        for (name, file) in &names.defined {
            // One moved or edited is there by the change that introduced it, if that is known.
            let new = names.added.contains_key(name).then_some(i);
            if let Some(by) = new.or_else(|| moved.get(name.as_str()).copied()) {
                let files = found.entry(name).or_default();
                files.entry(file).or_insert(by);
            }
        }
    }
    let first = |(name, files): (&'a str, HashMap<&str, usize>)| {
        let first = files.into_values().min()?;
        Some((name, first))
    };
    found.into_iter().filter_map(first).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_told_from_uses_in_many_languages() {
        for (line, name) in [
            ("pub(crate) async fn load_page(x: u32) {", "load_page"),
            ("    def helper_one(self):", "helper_one"),
            ("    def self.build_all", "build_all"),
            ("export default function renderRow(props) {", "renderRow"),
            ("func (s *Server) Handle(w Writer) {", "Handle"),
            ("func Start() error {", "Start"),
            ("public enum class Colour {", "Colour"),
            ("    public static int Count(string s)", "Count"),
            (
                "    private async Task<int> LoadAsync() => Run();",
                "LoadAsync",
            ),
            ("static char *next_word(char *s)", "next_word"),
            ("#define MAX_ROWS 10", "MAX_ROWS"),
            ("macro_rules! check_all {", "check_all"),
            ("    const LIMIT: usize = 4;", "LIMIT"),
            ("export const makeRow = (x) => {", "makeRow"),
            ("type Handler func(int)", "Handler"),
        ] {
            assert_eq!(
                definitions(line).into_iter().collect::<Vec<_>>(),
                [name],
                "{line}"
            );
        }
        for line in [
            "    return helper(x)",
            "    helper(x);",
            "    let value = helper(x);",
            "    self.helper(x)",
            "    if helper(x) {",
            "    var total = 0;",
            "    foo.bar(baz) {",
            "    new Widget(x)",
        ] {
            assert!(
                definitions(line).is_empty(),
                "{line}: {:?}",
                definitions(line)
            );
        }
    }

    fn names(path: &str, removed: &[&str], added: &[&str]) -> Names {
        let lines = |l: &[&str]| l.iter().map(|&s| s.to_owned()).collect::<Vec<_>>();
        read(&[Hunk {
            path: path.to_owned(),
            old_path: path.to_owned(),
            new_start: 10,
            removed: lines(removed),
            added: lines(added),
            ..Hunk::default()
        }])
    }

    #[test]
    fn the_first_change_to_define_a_name_introduced_it() {
        let changes = [
            names("a.rs", &[], &["fn helper() {}", "fn gone() {}"]),
            // An edited header and a moved one introduce nothing.
            names("a.rs", &["fn helper() {}"], &["fn helper(x: u32) {}"]),
            names("a.rs", &["fn gone() {}"], &[]),
            names("README.md", &[], &["the class Prose"]),
        ];
        let found = definers(changes.iter().enumerate());
        assert_eq!(found.get("helper"), Some(&0));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_name_is_there_until_its_last_definition_goes() {
        let changes = [
            names("a.rs", &[], &["fn helper() {}"]),
            names("b.rs", &[], &["fn helper() {}"]),
            names("a.rs", &["fn helper() {}"], &[]),
            names("b.rs", &["fn helper() {}"], &[]),
        ];
        let after = |n: usize| {
            let found = definers(changes[..n].iter().enumerate());
            found.get("helper").copied()
        };
        assert_eq!([after(2), after(3), after(4)], [Some(0), Some(1), None]);
    }

    #[test]
    fn submodules_and_lines_a_program_made_hold_no_names() {
        let bump = format!("Subproject commit {}", "a".repeat(40));
        assert_eq!(names("sub", &[], &[&bump]), Names::default());
        let long = "func (".repeat(1000);
        assert_eq!(names("a.min.js", &[], &[&long]), Names::default());
    }

    #[test]
    fn uses_leave_out_comments_strings_and_own_names() {
        let names = names(
            "a.rs",
            &[],
            &[
                "fn mine() {",
                "    helper(1); // not commented",
                "    \"quoted\"",
                "}",
            ],
        );
        assert_eq!(names.used.keys().collect::<Vec<_>>(), ["helper"]);
        assert_eq!(names.used["helper"], ("a.rs".to_owned(), 11));
    }
}
