//! What is around an identifier: the comments above its definition, the types and functions it
//! is in, and whether its expression calls or imports it.
use super::roles::{callable, field};
use super::source;
use tree_sitter::Node;

/// The row a definition starts at, with the comments and attributes right above it.
pub(super) fn first_row(extent: Node) -> usize {
    let mut row = extent.start_position().row;
    let mut above = extent.prev_sibling();
    while let Some(node) = above {
        let note = node.kind().contains("comment") || node.kind() == "attribute_item";
        // Rust's doc comments take their line break: they end at the start of the next line.
        let next = node.end_position().row + usize::from(node.end_position().column > 0) >= row;
        above = node.prev_sibling();
        // Not a comment at the end of a line of code.
        let own_line = above.is_none_or(|n| {
            n.end_position().row < node.start_position().row || n.end_position().column == 0
        });
        if !(note && next && own_line) {
            break;
        }
        row = node.start_position().row.min(row);
    }
    row
}

/// Whether `extent` may assign a variable that exists already.
pub(super) fn assigned(extent: Node) -> bool {
    extent.kind() == "assignment"
        || extent.kind() == "expression_statement"
            && extent
                .named_child(0)
                .is_some_and(|n| n.kind() == "assignment")
}

/// The name of a definition in what it is in: `Parser::read`.
pub(super) fn qualified(node: Node, extent: Node, text: &str) -> String {
    let own = node
        .parent()
        .filter(|p| p.kind() == "method_declaration")
        .and_then(|method| scope_name(method, text))
        .unwrap_or_else(|| written(node, text));
    match around(extent, text) {
        Some(around) => format!("{around}::{own}"),
        None => own,
    }
}

/// The name as its definition writes it: `Parser::read` for a C++ member defined outside.
fn written(node: Node, text: &str) -> String {
    let outer = std::iter::successors(Some(node), |n| {
        n.parent().filter(|p| p.kind() == "qualified_identifier")
    });
    source(outer.last().unwrap_or(node), text).trim().to_owned()
}

/// The types, modules and functions `node` is in, outermost first, as `Parser::read`.
pub(super) fn around(node: Node, text: &str) -> Option<String> {
    let mut names = Vec::new();
    let mut child = node;
    while let Some(parent) = child.parent() {
        // The name, or a parameter's type, of what it is the name of isn't in it.
        let named = match field(parent, child) {
            Some("type") => parent.kind() != "type_spec",
            field => matches!(field, Some("name" | "trait" | "receiver")),
        };
        if !named && let Some(name) = scope_name(parent, text) {
            names.push(name);
        }
        child = parent;
    }
    names.reverse();
    (!names.is_empty()).then(|| names.join("::"))
}

fn scope_name(node: Node, text: &str) -> Option<String> {
    let kind = node.kind();
    let named = callable(node)
        || matches!(
            kind,
            "impl_item"
                | "trait_item"
                | "mod_item"
                | "struct_item"
                | "enum_item"
                | "union_item"
                | "class_definition"
                | "class_declaration"
                | "abstract_class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "internal_module"
                | "class_specifier"
                | "struct_specifier"
                | "union_specifier"
                | "enum_specifier"
                | "namespace_definition"
                | "type_spec"
        );
    if !named {
        return None;
    }
    let own = if kind == "impl_item" {
        node.child_by_field_name("type")?
    } else {
        super::name(node)?
    };
    let own = plain_type(&written(own, text));
    // Go writes a method's type before it: `func (s *Server) Serve()`.
    let receiver = node.child_by_field_name("receiver").and_then(|r| {
        let named = r.named_child(0)?.child_by_field_name("type")?;
        Some(plain_type(source(named, text)))
    });
    Some(match receiver {
        Some(receiver) => format!("{receiver}::{own}"),
        None => own,
    })
}

/// `Vec` of `Vec<T>`, `*Vec[T]`.
fn plain_type(name: &str) -> String {
    let name = name.trim().trim_start_matches(['*', '&']).trim();
    let end = name.find(['<', '[']).unwrap_or(name.len());
    name[..end].trim().to_owned()
}

/// Whether an identifier alone names it: not a member, a path's last part or a named argument.
pub(super) fn plain(node: Node) -> bool {
    if !matches!(
        node.kind(),
        "identifier" | "shorthand_property_identifier" | "shorthand_field_identifier"
    ) && node.kind() != "type_identifier"
    {
        return false;
    }
    let Some(parent) = node.parent() else {
        return true;
    };
    match parent.kind() {
        "scoped_identifier"
        | "scoped_type_identifier"
        | "qualified_identifier"
        | "keyword_argument" => field(parent, node) != Some("name"),
        "attribute" | "member_expression" => {
            !matches!(field(parent, node), Some("attribute" | "property"))
        }
        "field_expression" | "field_initializer" => field(parent, node) != Some("field"),
        // The arguments of a Rust macro are not parsed: `a.b` is three tokens.
        "token_tree" => node
            .prev_sibling()
            .is_none_or(|p| !matches!(p.kind(), "." | "::")),
        _ => true,
    }
}

pub(super) fn imported(node: Node) -> bool {
    std::iter::successors(node.parent(), |n| n.parent())
        .take_while(|n| !callable(*n) && !n.kind().ends_with("_statement") || import(n.kind()))
        .any(|n| import(n.kind()))
}

fn import(kind: &str) -> bool {
    matches!(
        kind,
        "use_declaration"
            | "import_statement"
            | "import_from_statement"
            | "future_import_statement"
            | "import_declaration"
            | "export_clause"
            | "using_declaration"
    )
}

pub(super) fn called(node: Node) -> bool {
    let mut at = node;
    while let Some(parent) = at.parent() {
        let field = field(parent, at);
        match (parent.kind(), field) {
            (
                "call_expression" | "call" | "generic_function" | "instantiation_expression",
                Some("function"),
            ) => {
                if matches!(parent.kind(), "call_expression" | "call") {
                    return true;
                }
            }
            ("new_expression", Some("constructor" | "type"))
            | ("macro_invocation", Some("macro")) => {
                return true;
            }
            ("decorator", _) => return true,
            ("scoped_identifier" | "qualified_identifier" | "template_function", Some("name"))
            | ("field_expression", Some("field"))
            | ("member_expression", Some("property"))
            | ("attribute", Some("attribute"))
            | ("selector_expression", Some("field"))
            | ("template_method", Some("name")) => {}
            // `name(…)` among the unparsed arguments of a Rust macro.
            ("token_tree", _) => {
                return at.next_sibling().is_some_and(|next| {
                    next.kind() == "token_tree"
                        && next.child(0).is_some_and(|open| open.kind() == "(")
                });
            }
            _ => return false,
        }
        at = parent;
    }
    false
}
