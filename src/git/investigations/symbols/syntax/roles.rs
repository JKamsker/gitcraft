//! What an identifier is where it stands in the syntax tree, for the grammars of
//! [`language`](super::language): the thing it defines, a local it binds, or a use.
use super::super::navigate::Kind;
use super::scopes::local;
use super::way::Way;
use super::{function, source};
use tree_sitter::Node;

pub(super) enum Role<'t> {
    Definition {
        extent: Node<'t>,
        kind: Kind,
    },
    /// A parameter or variable of a function, bound in `scope` and used `from` a byte `to`
    /// another one.
    Local {
        extent: Node<'t>,
        scope: Node<'t>,
        from: usize,
        to: usize,
        /// Bytes among these where it is another one.
        except: std::ops::Range<usize>,
        /// Bound once more in the same scope it is the same variable: not so in Rust.
        same: bool,
    },
    Use,
}

/// Patterns that bind the names in them.
fn pattern(kind: &str) -> bool {
    matches!(
        kind,
        "tuple_pattern"
            | "tuple_struct_pattern"
            | "struct_pattern"
            | "field_pattern"
            | "slice_pattern"
            | "ref_pattern"
            | "mut_pattern"
            | "reference_pattern"
            | "captured_pattern"
            | "or_pattern"
            | "match_pattern"
            | "pattern_list"
            | "list_pattern"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "typed_parameter"
            | "object_pattern"
            | "array_pattern"
            | "pair_pattern"
            | "rest_pattern"
            | "assignment_pattern"
            | "object_assignment_pattern"
            | "expression_list"
            | "structured_binding_declarator"
    )
}

/// What can have parameters: the function, closure or signature they are of.
pub(super) fn callable(node: Node) -> bool {
    function(node)
        || matches!(
            node.kind(),
            "closure_expression"
                | "lambda"
                | "lambda_expression"
                | "func_literal"
                | "generator_function"
                | "generator_function_declaration"
        )
}

/// What the identifier at the end of `way` is.
pub(super) fn role<'t>(way: &Way<'t>, text: &str, family: Option<&str>) -> Role<'t> {
    let mut at = way.end();
    let mut called = false;
    for parent in way.above(at) {
        let field = way.field(at);
        match parent.kind() {
            // `int (*read)(int)` declares a variable, `int *read(int)` a function.
            "function_declarator" if field == Some("declarator") => {
                // The innermost: `int (*pick(int))(int)` is a function that returns one.
                called |= !at.named_child(0).is_some_and(|inner| {
                    at.kind() == "parenthesized_declarator" && inner.kind() == "pointer_declarator"
                });
            }
            "pointer_declarator"
            | "array_declarator"
            | "init_declarator"
            | "attributed_declarator"
            | "reference_declarator"
            | "parenthesized_declarator"
                if !matches!(field, Some("value" | "size")) => {}
            // `template <> void read<int>()` defines one of its forms.
            "qualified_identifier" | "template_function" if field == Some("name") => {}
            "tuple" | "list" if targets(way, parent) => {}
            // `type Row = …` of Python.
            "type" if way.field(parent) == Some("left") => {}
            // A unit variant or a constant in a pattern is a use of it.
            kind if pattern(kind)
                && !matches!(field, Some("type" | "right" | "key" | "condition"))
                && !(kind == "field_pattern"
                    && field == Some("name")
                    && parent.child_by_field_name("pattern").is_some()) => {}
            "attribute" | "member_expression" => return member(way, parent, field, text),
            _ => return classify(way, at, parent, called, text, family),
        }
        at = parent;
    }
    Role::Use
}

/// Whether `list` is what a `with … as (a, b)` binds.
fn targets(way: &Way, list: Node) -> bool {
    way.above(list)
        .find(|n| !matches!(n.kind(), "tuple" | "list"))
        .is_some_and(|n| n.kind() == "as_pattern_target")
}

/// `self.size = 0`, `exports.read = …` and `Reader.prototype.read = …` define a member; any
/// other `a.b` uses one.
fn member<'t>(way: &Way<'t>, access: Node<'t>, field: Option<&str>, text: &str) -> Role<'t> {
    let of = access.child_by_field_name("object");
    let own = of.map_or("", |of| source(of, text));
    let defines = matches!(field, Some("attribute" | "property"))
        && (matches!(own, "self" | "cls" | "this" | "exports" | "module.exports")
            || own.ends_with(".prototype"));
    let assignment = way.above(access).find(|n| !pattern(n.kind()));
    match assignment {
        Some(assignment)
            if defines
                && matches!(assignment.kind(), "assignment" | "assignment_expression")
                && assignment
                    .child_by_field_name("left")
                    .is_some_and(|left| left.byte_range().contains(&access.start_byte())) =>
        {
            let value = assignment.child_by_field_name("right");
            Role::Definition {
                extent: whole(way, assignment),
                kind: if value.is_some_and(callable) {
                    Kind::Function
                } else {
                    Kind::Field
                },
            }
        }
        _ => Role::Use,
    }
}

/// `at` is the identifier or the declarator or pattern it is in, and `parent` what that is in.
fn classify<'t>(
    way: &Way<'t>,
    at: Node<'t>,
    parent: Node<'t>,
    called: bool,
    text: &str,
    family: Option<&str>,
) -> Role<'t> {
    let is = |kind| Role::Definition {
        extent: whole(way, parent),
        kind,
    };
    let field = way.field(at);
    // What a class of Python assigns in its body is the class's, in a function too.
    let class = |n: &Node| n.kind() == "class_definition";
    let inside = way
        .above(parent)
        .find(|n| callable(*n) || class(n))
        .is_some_and(callable);
    let has_body = parent.child_by_field_name("body").is_some();
    match (parent.kind(), field) {
        // Without parameters it is something else the grammar doesn't know, such as a C++ class
        // in a header read as C.
        ("function_definition", Some("declarator")) if called => is(Kind::Function),
        (
            "function_item"
            | "function_definition"
            | "function_declaration"
            | "generator_function_declaration"
            | "generator_function"
            | "function_expression"
            | "method_definition"
            | "method_declaration",
            Some("name"),
        ) => is(Kind::Function),
        (
            "function_signature_item"
            | "function_signature"
            | "method_signature"
            | "abstract_method_signature"
            | "method_elem",
            Some("name"),
        ) => is(Kind::Declaration),
        (
            "struct_item"
            | "enum_item"
            | "union_item"
            | "trait_item"
            | "class_definition"
            | "class_declaration"
            | "abstract_class_declaration"
            | "class"
            | "interface_declaration"
            | "enum_declaration"
            | "type_spec"
            | "concept_definition",
            Some("name"),
        ) => is(Kind::Type),
        // Without a body, `struct buffer *b` only mentions it.
        (
            "struct_specifier" | "class_specifier" | "union_specifier" | "enum_specifier",
            Some("name"),
        ) if has_body => is(Kind::Type),
        (
            "type_item"
            | "associated_type"
            | "type_alias_declaration"
            | "type_alias"
            | "alias_declaration"
            | "namespace_alias_definition",
            Some("name"),
        )
        | ("type_definition", Some("declarator"))
        | ("type_alias_statement", Some("left")) => is(Kind::Alias),
        ("const_item" | "static_item", Some("name")) => is(Kind::Constant),
        ("mod_item" | "internal_module" | "module" | "namespace_definition", Some("name")) => {
            is(Kind::Module)
        }
        ("macro_definition" | "preproc_def" | "preproc_function_def", Some("name")) => {
            is(Kind::Macro)
        }
        ("enum_variant" | "enumerator" | "enum_assignment" | "enum_body", Some("name")) => {
            Role::Definition {
                extent: if parent.kind() == "enum_body" {
                    at
                } else {
                    parent
                },
                kind: Kind::Member,
            }
        }
        ("field_declaration", Some("declarator")) if called => is(Kind::Declaration),
        ("field_declaration", Some("name" | "declarator"))
        | ("property_signature" | "public_field_definition", Some("name"))
        | ("field_definition", Some("property")) => is(Kind::Field),
        // `constructor(private size: number)` declares a field too.
        ("required_parameter" | "optional_parameter", Some("pattern"))
            if parent.children(&mut parent.walk()).any(|c| {
                matches!(
                    c.kind(),
                    "accessibility_modifier" | "override_modifier" | "readonly"
                )
            }) =>
        {
            is(Kind::Field)
        }
        ("pair", Some("key")) if parent.child_by_field_name("value").is_some_and(callable) => {
            is(Kind::Function)
        }
        // In a function, `lock_guard lock(mutex);` is a variable.
        ("declaration", Some("declarator")) if called && !inside => is(Kind::Declaration),
        // `const { read } = require('./wire')` imports it, as `import { read }` does.
        ("variable_declarator", Some("name")) if !inside && required(parent, text) => Role::Use,
        ("variable_declarator", Some("name")) if !inside => {
            let value = parent.child_by_field_name("value");
            is(match value {
                Some(value) if callable(value) => Kind::Function,
                Some(value) if value.kind() == "class" => Kind::Type,
                _ => Kind::Variable,
            })
        }
        // The names a module's own `for` and `with` bind stay after them.
        ("for_statement", Some("left")) | ("as_pattern_target", _)
            if !inside && family == Some("Python") =>
        {
            Role::Definition {
                extent: at,
                kind: Kind::Variable,
            }
        }
        ("const_spec", Some("name")) if !inside => is(Kind::Constant),
        ("var_spec", Some("name"))
        | ("declaration", Some("declarator"))
        | ("assignment", Some("left"))
            if !inside =>
        {
            is(Kind::Variable)
        }
        _ => local(way, at, parent, text, family),
    }
}

/// Whether a declaration's value is a module of CommonJS, or something of one.
pub(super) fn required(declarator: Node, text: &str) -> bool {
    let mut value = declarator.child_by_field_name("value");
    while let Some(member) = value.filter(|v| v.kind() == "member_expression") {
        value = member.child_by_field_name("object");
    }
    value
        .filter(|v| v.kind() == "call_expression")
        .and_then(|call| call.child_by_field_name("function"))
        .is_some_and(|f| source(f, text) == "require")
}

/// The statement a definition is the whole of, with its decorators, `template` or `export`.
pub(super) fn whole<'t>(way: &Way<'t>, node: Node<'t>) -> Node<'t> {
    let mut at = node;
    for parent in way.above(node) {
        let only = match parent.kind() {
            "decorated_definition"
            | "template_declaration"
            | "export_statement"
            | "expression_statement" => true,
            // One of several in `const a = 1, b = 2` or a `var ( … )` group is itself.
            "lexical_declaration"
            | "variable_declaration"
            | "const_declaration"
            | "var_declaration"
            | "type_declaration"
            | "var_spec_list" => parent.named_child_count() == 1,
            _ => false,
        };
        if !only {
            break;
        }
        at = parent;
    }
    at
}
