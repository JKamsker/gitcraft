//! Every occurrence of one name in a source file: whether the syntax defines it there, calls
//! it, imports it or uses it, and which local variable or parameter it is, if any.
use super::super::navigate::{Definition, Reference, Use, words};
use super::around;
use super::roles::{self, Role};
use super::{family, language, source};
use std::time::{Duration, Instant};
use tree_sitter::{Node, ParseOptions, Parser, Tree};

/// At most so many occurrences are looked at in one file.
const MAX_OCCURRENCES: usize = 2000;
/// A definition's text is cut past this.
const MAX_BODY: usize = 256 * 1024;
const MAX_LINE: usize = 240;

#[derive(Debug, Default)]
pub(in crate::git::investigations::symbols) struct Found {
    pub definitions: Vec<Definition>,
    pub locals: Vec<Local>,
    pub uses: Vec<Used>,
    /// Occurrences that are keywords or built-in types: (line, which on it).
    pub not_names: Vec<(usize, usize)>,
    /// In comments, strings and the text of C macros.
    pub in_text: usize,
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
    /// A type parameter: `struct size` isn't the variable `size`.
    is_type: bool,
}

#[derive(Debug)]
pub(in crate::git::investigations::symbols) struct Used {
    pub reference: Reference,
    at: (usize, usize),
    /// Which of the file's `locals` it is.
    pub local: Option<usize>,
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

/// `None`: cancelled, or not parsed in two seconds.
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
    let lines: Vec<&str> = text.split('\n').collect();
    let mut plain = Vec::new();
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
            // `words` borrows from the line, so its place in it is the word's byte.
            let byte = from + (word.as_ptr() as usize - line.as_ptr() as usize);
            let at = (row + 1, nth);
            let Some(node) = identifier(&tree, text, byte, name) else {
                if keyword(&tree, byte, name) {
                    found.not_names.push(at);
                } else {
                    found.in_text += 1;
                }
                continue;
            };
            match roles::role(node, text, family(path)) {
                Role::Definition { extent, kind } => {
                    let definition = definition(node, extent, kind, text, &lines);
                    // A script assigns a variable again and again: its first is the definition.
                    let again = around::assigned(extent)
                        && found
                            .definitions
                            .iter()
                            .any(|d| d.qualified == definition.qualified);
                    if !again {
                        found.definitions.push(definition);
                        continue;
                    }
                }
                Role::Local {
                    extent,
                    scope,
                    from,
                } => {
                    found.locals.push(Local {
                        definition: definition(
                            node,
                            extent,
                            super::super::navigate::Kind::Local,
                            text,
                            &lines,
                        ),
                        function: around::around(node, text).unwrap_or_default(),
                        at,
                        from,
                        to: scope.end_byte(),
                        is_type: is_type(node),
                    });
                    continue;
                }
                Role::Use => {}
            }
            if around::plain(node) {
                plain.push((found.uses.len(), byte, is_type(node)));
            }
            found.uses.push(Used {
                reference: Reference {
                    kind: used(node),
                    path: String::new(),
                    line: row + 1,
                    text: line.trim().chars().take(MAX_LINE).collect(),
                    inside: around::around(node, text),
                },
                at,
                local: None,
            });
        }
    }
    // The binding nearest before a use is the one it is: an inner scope starts later.
    for (index, byte, is_type) in plain {
        found.uses[index].local = found
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| l.is_type == is_type && (l.from..l.to).contains(&byte))
            .max_by_key(|(_, l)| l.from)
            .map(|(i, _)| i);
    }
    Some(found)
}

fn is_type(node: Node) -> bool {
    node.kind() == "type_identifier"
}

fn parse(path: &str, text: &str, active: &dyn Fn() -> bool) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language(path)?).ok()?;
    let began = Instant::now();
    let mut stop =
        |_: &tree_sitter::ParseState| !active() || began.elapsed() > Duration::from_secs(2);
    parser.parse_with_options(
        &mut |offset, _| text.as_bytes().get(offset..).unwrap_or_default(),
        None,
        Some(ParseOptions::new().progress_callback(&mut stop)),
    )
}

fn leaf<'t>(tree: &'t Tree, byte: usize, name: &str) -> Option<Node<'t>> {
    tree.root_node()
        .descendant_for_byte_range(byte, byte + name.len())
}

/// The identifier `name` is at `byte`: not a comment, a string or a keyword.
fn identifier<'t>(tree: &'t Tree, text: &str, byte: usize, name: &str) -> Option<Node<'t>> {
    let node = leaf(tree, byte, name)?;
    // Rust's `r#type` and JavaScript's `#field` are the name with a mark.
    let own = source(node, text);
    let own = own
        .strip_prefix("r#")
        .or(own.strip_prefix('#'))
        .unwrap_or(own);
    (node.is_named() && node.kind().contains("identifier") && own == name).then_some(node)
}

/// Whether what is at `byte` is a word of the language, as `if`, `self` or `u32` are.
fn keyword(tree: &Tree, byte: usize, name: &str) -> bool {
    leaf(tree, byte, name).is_some_and(|node| {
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
                ))
    })
}

fn used(node: Node) -> Use {
    if around::imported(node) {
        Use::Import
    } else if around::called(node) {
        Use::Call
    } else {
        Use::Other
    }
}

fn definition(
    node: Node,
    extent: Node,
    kind: super::super::navigate::Kind,
    text: &str,
    lines: &[&str],
) -> Definition {
    let (mut first, mut last) = (around::first_row(extent), extent.end_position().row);
    // A node that takes its line break ends at the start of the next line.
    if extent.end_position().column == 0 && last > first {
        last -= 1;
    }
    let row = node.start_position().row;
    (first, last) = (first.min(row), last.max(row).min(lines.len() - 1));
    let mut body = lines[first..=last].join("\n");
    if body.len() > MAX_BODY {
        let end = (0..=MAX_BODY).rev().find(|i| body.is_char_boundary(*i));
        body.truncate(end.unwrap_or(0));
    }
    Definition {
        kind,
        qualified: around::qualified(node, extent, text),
        path: String::new(),
        line: row + 1,
        first: first + 1,
        body,
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
