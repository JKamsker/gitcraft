//! Every occurrence of one name in a source file: whether the syntax defines it there, calls
//! it, imports it or uses it, and which local variable or parameter it is, if any.
use super::super::navigate::{Definition, Reference, Use, words};
use super::around;
use super::roles::{self, Role};
use super::scopes;
use super::way::Way;
use super::{family, language, source};
use std::ops::Range;
use std::time::{Duration, Instant};
use tree_sitter::{Language, Node, ParseOptions, Parser, Tree};

/// At most so many occurrences are looked at in one file.
const MAX_OCCURRENCES: usize = 2000;
/// How long a file may take to parse, and then for its occurrences to be looked at.
/// Tests are about what is found, on machines however busy.
const MAX_TIME: Duration = Duration::from_secs(if cfg!(test) { 60 } else { 2 });
/// The text of a variable's declaration is cut past this.
const MAX_LOCAL: usize = 16 * 1024;
const MAX_LINE: usize = 240;
/// On a line longer than this (minified code) a definition is its own text, not whole lines.
const LONG_LINE: usize = 1000;

#[derive(Debug, Default)]
pub(in crate::git::investigations::symbols) struct Found {
    pub definitions: Vec<Definition>,
    pub locals: Vec<Local>,
    pub uses: Vec<Used>,
    /// Occurrences that are keywords, built-in types or labels: (line, which on it).
    pub not_names: Vec<(usize, usize)>,
    /// The bytes of those in comments, strings and the text of C macros.
    pub in_text: Vec<usize>,
    /// Occurrences past those looked at.
    pub unseen: usize,
    pub broken: bool,
}

/// A parameter or variable of a function.
#[derive(Debug)]
pub(in crate::git::investigations::symbols) struct Local {
    pub definition: Definition,
    pub function: String,
    /// Where on its line the binding is.
    at: (usize, usize),
    /// The bytes it can be used in.
    from: usize,
    to: usize,
    except: Range<usize>,
    /// The function or block, and where it starts.
    scope: (usize, usize),
    /// The pattern or statement that binds it.
    extent: usize,
    /// A type parameter: `struct size` isn't the variable `size`. `None`: it may be used as
    /// either.
    is_type: Option<bool>,
}

#[derive(Debug)]
pub(in crate::git::investigations::symbols) struct Used {
    pub reference: Reference,
    at: (usize, usize),
    /// Which of the file's `locals` it is.
    pub local: Option<usize>,
}

impl Local {
    /// Whether the name at `byte` can be this one.
    fn reaches(&self, byte: usize) -> bool {
        (self.from..self.to).contains(&byte) && !self.except.contains(&byte)
    }

    /// How many of the occurrences `in_text` are where it can be used.
    pub fn in_text(&self, in_text: &[usize]) -> usize {
        let used = |at: &&usize| self.reaches(**at);
        in_text.iter().filter(used).count()
    }
}

impl Found {
    /// The local that the occurrence at (line, which on it) binds or uses.
    pub fn local_at(&self, at: (usize, usize)) -> Option<usize> {
        self.locals
            .iter()
            .position(|l| l.at == at)
            .or_else(|| self.uses.iter().find(|u| u.at == at)?.local)
    }
}

/// `None`: cancelled, or not done in the time a file has.
pub(in crate::git::investigations::symbols) fn scan(
    path: &str,
    text: &str,
    name: &str,
    active: &dyn Fn() -> bool,
) -> Option<Found> {
    let tree = parse(path, text, active)?;
    let mut found = Found {
        broken: tree.root_node().has_error(),
        ..Found::default()
    };
    let began = Instant::now();
    let family = family(path);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut plain = Vec::new();
    let mut members = Vec::new();
    // The functions of Python that say a name is of the module or of the function around.
    let mut outer = Vec::new();
    let mut global = Vec::new();
    let mut start = 0;
    let mut seen = 0;
    for (row, line) in lines.iter().enumerate() {
        let from = start;
        start += line.len() + 1;
        // Most lines don't have it at all.
        if !line.contains(name) {
            continue;
        }
        let hits = words(Some(path), line);
        let hits = hits.into_iter().filter(|(_, word)| *word == name);
        for (nth, (_, word)) in hits.enumerate() {
            seen += 1;
            if seen > MAX_OCCURRENCES {
                found.unseen += 1;
                continue;
            }
            if !active() || began.elapsed() > MAX_TIME {
                return None;
            }
            // `words` borrows from the line, so its place in it is the word's byte.
            let byte = from + (word.as_ptr() as usize - line.as_ptr() as usize);
            let at = (row + 1, nth);
            let way = Way::to(&tree, byte);
            let node = way.end();
            if !identifier(node, text, name) {
                if keyword(node, byte, name) {
                    found.not_names.push(at);
                } else {
                    found.in_text.push(byte);
                }
                continue;
            }
            if around::label(&way) {
                found.not_names.push(at);
                continue;
            }
            // A binding that is no new name: the local it binds again.
            let mut again = None;
            match roles::role(&way, text, family) {
                Role::Definition { extent, kind } => {
                    let definition = definition(&way, extent, kind, text, &lines);
                    // A script assigns a variable again and again: its first is the definition.
                    let target =
                        family == Some("Python") && kind == super::super::navigate::Kind::Variable;
                    let assigned = (target || around::assigned(extent))
                        && found
                            .definitions
                            .iter()
                            .any(|d| d.qualified == definition.qualified);
                    if !assigned {
                        if around::member(&way) && around::assigned(extent) {
                            let used = mention(&way, text, at, line);
                            members.push((found.definitions.len(), used));
                        }
                        found.definitions.push(definition);
                        continue;
                    }
                }
                Role::Local { scope, .. } if outer.contains(&scope.id()) => {}
                Role::Local {
                    extent,
                    scope,
                    from,
                    to,
                    except,
                    same,
                } => {
                    let is_type =
                        around::is_type(&way, family).filter(|_| !scopes::value_parameter(&way));
                    // Twice in one pattern, as in `A(x) | B(x)`, is one too.
                    let bound = |l: &Local| {
                        l.scope.0 == scope.id()
                            && l.is_type == is_type
                            && (same || l.extent == extent.id())
                    };
                    again = found.locals.iter().position(bound);
                    if again.is_none() {
                        let local = super::super::navigate::Kind::Local;
                        found.locals.push(Local {
                            definition: definition(&way, extent, local, text, &lines),
                            function: around::around(&way, node, text).unwrap_or_default(),
                            at,
                            from,
                            to,
                            except,
                            scope: (scope.id(), scope.start_byte()),
                            extent: extent.id(),
                            is_type,
                        });
                        continue;
                    }
                }
                Role::Use => {}
            }
            if way
                .parent(node)
                .is_some_and(|p| matches!(p.kind(), "global_statement" | "nonlocal_statement"))
            {
                let function = way.above(node).find(|n| roles::callable(*n));
                outer.extend(function.map(|f| f.id()));
                let of_module = way
                    .parent(node)
                    .is_some_and(|p| p.kind() == "global_statement");
                global.extend(function.filter(|_| of_module).map(|f| f.byte_range()));
            }
            if again.is_none() && around::plain(&way) {
                plain.push((found.uses.len(), byte, around::is_type(&way, family)));
            }
            found.uses.push(Used {
                local: again,
                ..mention(&way, text, at, line)
            });
        }
    }
    // The binding nearest before a use is the one it is: an inner scope starts later.
    for (index, byte, is_type) in plain {
        found.uses[index].local = found
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| is_type.is_none() || l.is_type.is_none() || l.is_type == is_type)
            .filter(|(_, l)| l.reaches(byte))
            // `global x` skips those of the functions around.
            .filter(|(_, l)| {
                let skipped = |f: &Range<usize>| f.contains(&byte) && !f.contains(&l.scope.1);
                !global.iter().any(skipped)
            })
            .max_by_key(|(_, l)| l.from)
            .map(|(i, _)| i);
    }
    use_declared(&mut found, members);
    Some(found)
}

/// `this.run = this.run.bind(this)` in a constructor doesn't define the method below it: the
/// `members` assigned (their definition's index, and themselves as a use) that the file
/// declares too are uses.
fn use_declared(found: &mut Found, members: Vec<(usize, Used)>) {
    for (index, used) in members.into_iter().rev() {
        let of = &found.definitions[index].qualified;
        if found
            .definitions
            .iter()
            .filter(|d| d.qualified == *of)
            .count()
            > 1
        {
            found.definitions.remove(index);
            let place = found.uses.partition_point(|u| u.at < used.at);
            found.uses.insert(place, used);
        }
    }
}

/// The occurrence `at` a place on `line` as a use.
fn mention(way: &Way, text: &str, at: (usize, usize), line: &str) -> Used {
    Used {
        reference: Reference {
            kind: used(way, text),
            path: String::new(),
            line: at.0,
            text: line.trim().chars().take(MAX_LINE).collect(),
            inside: around::around(way, way.end(), text),
        },
        at,
        local: None,
    }
}

/// The grammar to read a file with: a header named as C's may be C++.
fn grammar(path: &str, text: &str) -> Option<Language> {
    let cpp = |line: &str| {
        let word = line
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or("");
        matches!(word, "class" | "namespace" | "template" | "using")
            || matches!(word, "public" | "private" | "protected") && line.contains(':')
    };
    if path.ends_with(".h") && text.lines().any(|line| cpp(line.trim_start())) {
        return language("a.hpp");
    }
    language(path)
}

fn parse(path: &str, text: &str, active: &dyn Fn() -> bool) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&grammar(path, text)?).ok()?;
    let began = Instant::now();
    let mut stop = |_: &tree_sitter::ParseState| !active() || began.elapsed() > MAX_TIME;
    parser.parse_with_options(
        &mut |offset, _| text.as_bytes().get(offset..).unwrap_or_default(),
        None,
        Some(ParseOptions::new().progress_callback(&mut stop)),
    )
}

/// Whether `node` is the identifier `name`: not a comment, a string or a keyword.
fn identifier(node: Node, text: &str, name: &str) -> bool {
    // Rust's `r#type` and JavaScript's `#field` are the name with a mark.
    let own = source(node, text);
    let own = own
        .strip_prefix("r#")
        .or(own.strip_prefix('#'))
        .unwrap_or(own);
    node.is_named() && node.kind().contains("identifier") && own == name
}

/// Whether what is at `byte` is a word of the language, as `if`, `self` or `u32` are.
fn keyword(node: Node, byte: usize, name: &str) -> bool {
    node.byte_range() == (byte..byte + name.len())
        && (!node.is_named()
            || matches!(
                node.kind(),
                "self"
                    | "super"
                    | "crate"
                    | "this"
                    | "true"
                    | "false"
                    | "none"
                    | "null"
                    | "nil"
                    | "undefined"
                    | "primitive_type"
                    | "predefined_type"
                    | "label_name"
            ))
}

fn used(way: &Way, text: &str) -> Use {
    if around::imported(way, text) {
        Use::Import
    } else if around::called(way) {
        Use::Call
    } else {
        Use::Other
    }
}

fn definition(
    way: &Way,
    extent: Node,
    kind: super::super::navigate::Kind,
    text: &str,
    lines: &[&str],
) -> Definition {
    let row = way.end().start_position().row;
    let (from, to) = (extent.start_position(), extent.end_position());
    let long = |row: usize| lines.get(row).is_some_and(|l| l.len() > LONG_LINE);
    let (first, mut body) = if long(from.row) || long(to.row) {
        (from.row, source(extent, text).to_owned())
    } else {
        // A node that takes its line break ends at the start of the next line.
        let last = to.row - usize::from(to.column == 0 && to.row > from.row);
        let first = around::first_row(extent).min(row);
        let last = last.max(row).min(lines.len() - 1);
        (first, lines[first..=last].join("\n"))
    };
    if kind == super::super::navigate::Kind::Local && body.len() > MAX_LOCAL {
        let end = (0..=MAX_LOCAL).rev().find(|i| body.is_char_boundary(*i));
        body.truncate(end.unwrap_or(0));
        body.shrink_to_fit();
    }
    Definition {
        kind,
        qualified: around::qualified(way, extent, text),
        path: String::new(),
        line: row + 1,
        first: first + 1,
        body,
    }
}

#[cfg(test)]
#[path = "bindings_tests.rs"]
mod bindings_tests;
#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
