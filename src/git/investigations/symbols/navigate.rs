//! Code navigation at an exact revision (#173 item 7): where a name is defined and used in the
//! files of one commit, and how its definition reads at another one (the other side of a diff).
//!
//! `git grep <commit>` names the files, `git cat-file` reads them at that commit, and
//! tree-sitter tells definitions, calls and other uses from comments and strings. The working
//! tree is never read. Names are matched, not resolved as a compiler would, so everything found
//! is *inferred*; what could not be analysed (another language, too big a file, a syntax error)
//! is part of the answer rather than left out.
mod pair;
mod partial;
mod search;
#[cfg(all(test, feature = "symbol-history"))]
mod tests;

pub(crate) use pair::Pair;

use super::{Reader, oid, syntax};
use search::Search;
use std::path::Path;
use unicode_normalization::char::is_combining_mark;

/// What is looked for, and where it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    pub name: String,
    /// The revision whose files are read; pinned to its commit first.
    pub rev: String,
    /// The file the name was picked in, whose language is the one searched. `None` searches
    /// every supported language.
    pub path: Option<String>,
    /// The line picked (from 1), and which of the name's occurrences on it (from 0).
    pub at: Option<(usize, usize)>,
    /// The other side of the diff: its revision, and the file's path there.
    pub other: Option<(String, String)>,
    /// `rev` is the diff's old side, and `other` the new one.
    pub old: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "symbol-history"),
    expect(dead_code, reason = "only the parsers make them")
)]
pub(crate) enum Kind {
    Function,
    /// A signature without a body: a trait or interface method, a C prototype.
    Declaration,
    Type,
    Alias,
    Constant,
    Variable,
    Field,
    /// A variant or a value of an enum.
    Member,
    Module,
    Macro,
    /// A parameter or variable of one function.
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Definition {
    pub kind: Kind,
    /// The name in the types, modules and functions around it: `Parser::read`.
    pub qualified: String,
    pub path: String,
    /// The line the name is on.
    pub line: usize,
    /// The first line of the definition, with the comments and attributes right above it.
    pub first: usize,
    /// Its whole lines.
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    not(feature = "symbol-history"),
    expect(dead_code, reason = "only the parsers make them")
)]
pub(crate) enum Use {
    Call,
    Import,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reference {
    pub kind: Use,
    pub path: String,
    pub line: usize,
    pub text: String,
    /// The function (or type) it is in.
    pub inside: Option<String>,
}

/// Why a file with the name was not analysed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    TooBig,
    NotText,
    /// Its path has a line break or isn't UTF-8.
    Path,
    /// Its object isn't in this clone (nothing is fetched).
    Missing,
    /// It could not be parsed in the time given to a file.
    Parse,
}

/// What the answer leaves out, so that it doesn't look complete when it isn't.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Limits {
    /// Files read and parsed.
    pub read: usize,
    /// Files in another language with the text, and on how many lines: not analysed.
    pub other_language: Vec<(String, usize)>,
    pub unread: Vec<(String, Why)>,
    /// Files left out because too many have the name.
    pub beyond: usize,
    /// Parsed files with syntax errors: something in them may be missed.
    pub broken: Vec<String>,
    /// Occurrences in comments, strings and the text of C macros.
    pub in_text: usize,
    /// Uses that are a local variable or parameter of the same name.
    pub shadowed: usize,
    /// References found past those kept.
    pub cut: usize,
    /// Occurrences not looked at, in files with too many of them.
    pub unseen: usize,
}

impl Limits {
    /// Whether a definition may exist in a file of the language that was not (fully) read.
    pub fn partial(&self) -> bool {
        self.beyond > 0 || !self.unread.is_empty() || !self.broken.is_empty() || self.unseen > 0
    }
}

/// The other revision, and what each definition is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Other {
    pub rev: String,
    /// One for each of the answer's definitions.
    pub pairs: Vec<Pair>,
    /// How many definitions of the name it has.
    pub definitions: usize,
    pub partial: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    /// The commit read.
    pub rev: String,
    /// The function the name is a variable or parameter of; nothing else was searched then.
    pub local: Option<String>,
    pub definitions: Vec<Definition>,
    /// Calls first, then imports and other uses, by file and line.
    pub references: Vec<Reference>,
    pub limits: Limits,
    pub other: Option<Other>,
}

/// The languages names can be followed in.
pub(crate) const LANGUAGES: &str = "Rust, Python, JavaScript, TypeScript, Go, C, C++";

/// The language names of the file at `path` are followed in, with those that share them;
/// `None` when they can't be in this build.
pub(crate) fn language(path: &str) -> Option<&'static str> {
    syntax::family(path)
}

/// The words of `line` that can be names, each with the character it starts at. `path` is the
/// file's: `$` is part of a name in JavaScript and TypeScript only.
pub(super) fn words<'a>(path: Option<&str>, line: &'a str) -> Vec<(usize, &'a str)> {
    let dollar = path.is_none_or(|p| syntax::family(p) == Some(syntax::SCRIPT));
    let mut out = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    let ends = std::iter::once((line.len(), ' '));
    for (at, (byte, c)) in line.char_indices().chain(ends).enumerate() {
        let word = c == '_' || c.is_alphanumeric() || (dollar && c == '$');
        // `é` may be an `e` and an accent over it.
        let word = word || open.is_some() && is_combining_mark(c);
        match open {
            None if word => open = Some((at, byte)),
            Some((start, from)) if !word => {
                open = None;
                if !line[from..].starts_with(|c: char| c.is_numeric()) {
                    out.push((start, &line[from..byte]));
                }
            }
            _ => {}
        }
    }
    out
}

/// The word at character `at` of `line`, and which of its occurrences on the line it is.
pub(crate) fn word_at(path: &str, line: &str, at: usize) -> Option<(String, usize)> {
    let words = words(Some(path), line);
    let index = words
        .iter()
        .position(|(start, word)| (*start..start + word.chars().count()).contains(&at))?;
    let word = words[index].1;
    let nth = words[..index].iter().filter(|(_, w)| *w == word).count();
    Some((word.to_owned(), nth))
}

fn is_name(name: &str) -> bool {
    name.len() <= 200 && matches!(words(None, name).as_slice(), [(0, word)] if *word == name)
}

/// Follows a name at the revision asked, and compares its definitions with the other one's.
pub(crate) fn find(repo: &Path, ask: &Ask, active: &dyn Fn() -> bool) -> Result<Answer, String> {
    if !cfg!(feature = "symbol-history") {
        return Err(crate::i18n::text("symbol-nav-disabled").into());
    }
    if !is_name(&ask.name) {
        return Err(crate::i18n::text("symbol-nav-not-a-word").into());
    }
    if let Some(path) = ask.path.as_deref().filter(|p| language(p).is_none()) {
        return Err(crate::i18n::message(
            "symbol-nav-unsupported",
            &[
                ("path", path.to_owned().into()),
                ("languages", LANGUAGES.into()),
            ],
        ));
    }
    let reader = Reader::new(repo, active);
    let rev = resolve(&reader, &ask.rev)?.ok_or_else(|| {
        crate::i18n::message("symbol-nav-no-revision", &[("rev", ask.rev.clone().into())])
    })?;
    let mut search = Search::new(&reader, &ask.name);
    if let (Some(path), Some(at)) = (&ask.path, ask.at)
        && let Some(local) = search.local(&rev, path, at)?
    {
        return Ok(local);
    }
    let side = search.side(&rev, ask.path.as_deref())?;
    let other = match &ask.other {
        Some((other, path)) => {
            let compared = compared(&reader, &mut search, &side, ask, (other, path));
            match compared {
                Err(_) if !reader.active() => {
                    return Err(crate::i18n::text("symbol-nav-stopped").into());
                }
                // Not in this clone, say: this side's answer stands without it.
                Err(rev) => Some(Other {
                    pairs: vec![Pair::Missing; side.definitions.len()],
                    rev,
                    definitions: 0,
                    partial: true,
                }),
                Ok(other) => other,
            }
        }
        None => None,
    };
    Ok(Answer { other, ..side })
}

/// The definitions of `side` at the other revision, whose file is at the path given. `None` when
/// there is no such revision; an error names the one that could not be read.
fn compared(
    reader: &Reader,
    search: &mut Search,
    side: &Answer,
    ask: &Ask,
    (other, path): (&str, &str),
) -> Result<Option<Other>, String> {
    let named = |_| other.to_owned();
    let Some(rev) = resolve(reader, other).map_err(named)? else {
        // A root commit has nothing before it; any other revision should be there.
        let first = other.strip_suffix('^').map(|child| resolve(reader, child));
        return match first {
            Some(Ok(Some(_))) => Ok(None),
            _ => Err(other.to_owned()),
        };
    };
    let near = ask.path.as_ref().map(|_| path);
    let theirs = search.side(&rev, near).map_err(|_| rev.clone())?;
    let renamed = ask.path.as_deref().zip(Some(path));
    Ok(Some(Other {
        pairs: pair::pairs(&side.definitions, &theirs.definitions, renamed),
        rev,
        definitions: theirs.definitions.len(),
        partial: theirs.limits.partial(),
    }))
}

/// The commit `rev` names now; `None` when there is none.
fn resolve(reader: &Reader, rev: &str) -> Result<Option<String>, String> {
    if rev.is_empty()
        || rev.len() > 256
        || rev.starts_with('-')
        || rev.chars().any(char::is_control)
    {
        return Ok(None);
    }
    let out = reader.run(
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
        vec![],
        // 128: `HEAD@{100}` past the end of the reflog, said by nothing else.
        &[0, 1, 128],
    )?;
    let id = String::from_utf8_lossy(&out).trim().to_owned();
    Ok(oid(&id).then_some(id))
}
