//! What is around an identifier: the comments above its definition, the types and functions it
//! is in, and whether its expression calls or imports it.
use super::roles::{callable, required};
use super::source;
use super::way::Way;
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
    let assignment = |n: Node| matches!(n.kind(), "assignment" | "assignment_expression");
    assignment(extent)
        || extent.kind() == "expression_statement" && extent.named_child(0).is_some_and(assignment)
}

/// Whether it is the `size` of `self.size`.
pub(super) fn member(way: &Way) -> bool {
    way.parent(way.end())
        .is_some_and(|p| matches!(p.kind(), "attribute" | "member_expression"))
}

/// The name of a definition in what it is in: `Parser::read`.
pub(super) fn qualified(way: &Way, extent: Node, text: &str) -> String {
    let node = way.end();
    let parent = way.parent(node);
    let own = parent
        .filter(|p| p.kind() == "method_declaration")
        .and_then(|method| scope_name(way, method, text))
        .unwrap_or_else(|| written(way, node, text));
    // `self.size = 0` in a method makes a field of the type, not of the method.
    let parameter = |p: Node| matches!(p.kind(), "required_parameter" | "optional_parameter");
    let of_type = (member(way) || parent.is_some_and(parameter))
        .then(|| joined(way, extent, text, |n| !callable(n)))
        .flatten();
    let of_prototype = parent
        .and_then(|p| p.child_by_field_name("object"))
        .and_then(|object| source(object, text).strip_suffix(".prototype"));
    match of_prototype
        .map(str::to_owned)
        .or(of_type)
        .or_else(|| around(way, extent, text))
    {
        Some(around) => format!("{around}::{own}"),
        None => own,
    }
}

/// The name as its definition writes it: `Parser::read` for a C++ member defined outside.
fn written(way: &Way, node: Node, text: &str) -> String {
    let outer = way
        .above(node)
        .take_while(|n| n.kind() == "qualified_identifier")
        .last();
    source(outer.unwrap_or(node), text).trim().to_owned()
}

/// The types, modules and functions `node` is in, outermost first, as `Parser::read`.
pub(super) fn around(way: &Way, node: Node, text: &str) -> Option<String> {
    joined(way, node, text, |_| true)
}

fn joined(way: &Way, node: Node, text: &str, wanted: impl Fn(Node) -> bool) -> Option<String> {
    let mut names = Vec::new();
    let mut child = node;
    for parent in way.above(node) {
        // The name, or a parameter's type, of what it is the name of isn't in it.
        let named = match way.field(child) {
            Some("type") => parent.kind() != "type_spec",
            field => matches!(field, Some("name" | "trait" | "receiver")),
        };
        if !named
            && wanted(parent)
            && let Some(name) = scope_name(way, parent, text)
        {
            names.push(name);
        }
        child = parent;
    }
    names.reverse();
    (!names.is_empty()).then(|| names.join("::"))
}

fn scope_name(way: &Way, node: Node, text: &str) -> Option<String> {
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
                | "class"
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
        super::name(node).or_else(|| given(way, node))?
    };
    let own = plain_type(source(own, text));
    // `exports.read = function` and `Reader.prototype.read = function`.
    let own = own.strip_prefix("module.").unwrap_or(&own);
    let own = own.strip_prefix("exports.").unwrap_or(own);
    let own = own.strip_prefix("this.").unwrap_or(own);
    let own = own.replace(".prototype.", "::");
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

/// The name that a field or an assignment gives the function or class `node`.
fn given<'t>(way: &Way<'t>, node: Node<'t>) -> Option<Node<'t>> {
    let parent = way.parent(node)?;
    let field = match parent.kind() {
        "public_field_definition" => "name",
        "field_definition" => "property",
        "assignment_expression" => "left",
        _ => return None,
    };
    parent.child_by_field_name(field)
}

/// `Vec` of `Vec<T>`, `*Vec[T]`.
fn plain_type(name: &str) -> String {
    let name = name.trim().trim_start_matches(['*', '&']).trim();
    let end = name.find(['<', '[']).unwrap_or(name.len());
    name[..end].trim().to_owned()
}

/// Whether an identifier alone names it: not a member, a path's last part or a named argument.
pub(super) fn plain(way: &Way) -> bool {
    let node = way.end();
    if !matches!(
        node.kind(),
        "identifier"
            | "type_identifier"
            | "shorthand_property_identifier"
            | "shorthand_field_identifier"
    ) {
        return false;
    }
    let Some(parent) = way.parent(node) else {
        return true;
    };
    let field = way.field(node);
    match parent.kind() {
        "scoped_identifier"
        | "scoped_type_identifier"
        | "qualified_identifier"
        | "keyword_argument" => field != Some("name"),
        "attribute" | "member_expression" => !matches!(field, Some("attribute" | "property")),
        "field_expression" | "field_initializer" => field != Some("field"),
        // `Server{addr: addr}` in Go: the first is the field, but `map[…]…{addr: 1}` has the
        // variable's value as a key.
        "literal_element" if way.field(parent) == Some("key") => way
            .above(parent)
            .find(|n| n.kind() != "keyed_element" && n.kind() != "literal_value")
            .filter(|n| n.kind() == "composite_literal")
            .and_then(|n| n.child_by_field_name("type"))
            .is_some_and(|t| {
                t.kind() != "type_identifier"
                    && t.kind() != "qualified_type"
                    && t.kind() != "generic_type"
            }),
        // The arguments of a Rust macro are not parsed: `a.b` is three tokens.
        "token_tree" => node
            .prev_sibling()
            .is_none_or(|p| !matches!(p.kind(), "." | "::")),
        _ => true,
    }
}

/// Whether it names a place to jump to or a lifetime, which are no variables.
pub(super) fn label(way: &Way) -> bool {
    let node = way.end();
    node.kind() == "statement_identifier"
        || way
            .parent(node)
            .is_some_and(|p| matches!(p.kind(), "lifetime" | "label"))
}

/// Whether it names a type rather than a value, which may share a name. `None`: either.
pub(super) fn is_type(way: &Way, family: Option<&str>) -> Option<bool> {
    let node = way.end();
    let is_type = node.kind() == "type_identifier";
    // C++'s `Lock lock(mutex);` reads as a function that takes a type.
    let argument = || {
        let mut above = way.above(node);
        above
            .next()
            .is_some_and(|p| p.kind() == "parameter_declaration" && p.child_count() == 1)
            && above.next().is_some_and(|p| p.kind() == "parameter_list")
            && above
                .next()
                .is_some_and(|p| p.kind() == "function_declarator")
            && above.next().is_some_and(|p| p.kind() == "declaration")
            && above.any(callable)
    };
    // In Go they can't share one.
    (family != Some("Go") && !(is_type && argument())).then_some(is_type)
}

pub(super) fn imported(way: &Way, text: &str) -> bool {
    // `const { read } = require('./wire')` of CommonJS.
    let mut at = way.end();
    for parent in way.above(at) {
        if parent.kind() == "variable_declarator" {
            if way.field(at) == Some("name") && required(parent, text) {
                return true;
            }
            break;
        }
        at = parent;
    }
    way.above(way.end())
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

pub(super) fn called(way: &Way) -> bool {
    let mut at = way.end();
    let mut generic = false;
    for parent in way.above(at) {
        match (parent.kind(), way.field(at)) {
            // `Map[int](1)` of Go reads as a conversion to a type.
            ("generic_type", Some("type")) => generic = true,
            ("qualified_type", Some("name")) => {}
            ("type_conversion_expression", Some("type")) => return generic,
            // `(self.run)(1)`, `this.run!(1)`
            ("parenthesized_expression" | "non_null_expression", _) => {}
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
                let next = at.next_sibling();
                let of_macro = next
                    .filter(|n| n.kind() == "!")
                    .and_then(|n| n.next_sibling());
                let arguments = |n: Node| n.child(0).is_some_and(|open| open.kind() == "(");
                return of_macro.or(next).is_some_and(|next| {
                    next.kind() == "token_tree" && (of_macro.is_some() || arguments(next))
                });
            }
            _ => return false,
        }
        at = parent;
    }
    false
}
