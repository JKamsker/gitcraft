//! What an identifier is where it stands in the syntax tree, for the grammars of
//! [`language`](super::language): the thing it defines, a local it binds, or a use.
use super::super::navigate::Kind;
use super::way::Way;
use super::{SCRIPT, function, source};
use tree_sitter::Node;

pub(super) enum Role<'t> {
    Definition {
        extent: Node<'t>,
        kind: Kind,
    },
    /// A parameter or variable of a function, used in `scope` after `from`.
    Local {
        extent: Node<'t>,
        scope: Node<'t>,
        from: usize,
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
                called |= at.kind() != "parenthesized_declarator";
            }
            "pointer_declarator"
            | "array_declarator"
            | "init_declarator"
            | "attributed_declarator"
            | "reference_declarator"
            | "parenthesized_declarator"
                if !matches!(field, Some("value" | "size")) => {}
            "qualified_identifier" if field == Some("name") => {}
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
    let inside = way.above(parent).any(callable);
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
        | ("type_definition", Some("declarator")) => is(Kind::Alias),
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
        ("variable_declarator", Some("name")) if !inside => {
            let value = parent.child_by_field_name("value");
            is(match value {
                Some(value) if callable(value) => Kind::Function,
                Some(value) if value.kind() == "class" => Kind::Type,
                _ => Kind::Variable,
            })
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

fn local<'t>(
    way: &Way<'t>,
    at: Node<'t>,
    parent: Node<'t>,
    text: &str,
    family: Option<&str>,
) -> Role<'t> {
    let node = way.end();
    let field = way.field(at);
    // In a pattern of Rust a capital is a constant or a variant, not a new name.
    let capital = source(node, text).starts_with(char::is_uppercase);
    if capital && family == Some("Rust") && node.kind() != "type_identifier" {
        return Role::Use;
    }
    let (python, script, go) = (
        family == Some("Python"),
        family == Some(SCRIPT),
        family == Some("Go"),
    );
    let bind = |scope: Option<Node<'t>>, extent: Node<'t>, from: usize| {
        scope.map_or(Role::Use, |scope| Role::Local {
            extent,
            scope,
            // Python's and JavaScript's are of the whole scope, whichever line binds them.
            from: if python || script && parent.kind() == "variable_declarator" {
                scope.start_byte()
            } else {
                from
            },
            same: python || go || script,
        })
    };
    let block = || {
        let var = |n: Node| n.kind() == "variable_declaration";
        if script && way.above(at).take(2).any(var) {
            return way.above(parent).find(|n| callable(*n));
        }
        let block = way.above(parent).find(|n| scope(*n, family))?;
        // The parameters of a Go function are of its outermost block.
        way.parent(block)
            .filter(|p| go && callable(*p))
            .or(Some(block))
    };
    // `x = <-c` and `for x = range` in Go assign, with `:=` they bind.
    let declares = || {
        !go || parent
            .children(&mut parent.walk())
            .any(|c| c.kind() == ":=")
    };
    match (parent.kind(), field) {
        // The value is worked out before the name is bound.
        ("let_declaration" | "let_condition", Some("pattern"))
        | ("variable_declarator" | "var_spec" | "const_spec", Some("name"))
        | ("assignment" | "short_var_declaration" | "lambda_capture_initializer", Some("left")) => {
            bind(block(), whole(way, parent), parent.end_byte())
        }
        ("named_expression", Some("name")) => bind(block(), parent, parent.end_byte()),
        ("declaration", Some("declarator")) => bind(block(), parent, at.end_byte()),
        ("for_expression" | "match_arm", Some("pattern"))
        | ("for_in_statement" | "for_range_loop", Some("left" | "declarator"))
        | ("catch_clause", Some("parameter"))
        | ("type_switch_statement", Some("alias")) => {
            // The guard of a match arm is in its pattern, and may use the names bound.
            let guard = at.child_by_field_name("condition");
            let from = guard.map_or(at.end_byte(), |guard| guard.start_byte());
            bind(Some(parent), at, from)
        }
        ("for_statement" | "range_clause" | "receive_statement", Some("left")) if declares() => {
            bind(block(), at, at.end_byte())
        }
        ("as_pattern_target", _) | ("as_pattern" | "except_clause", Some("alias")) => {
            bind(block(), at, at.end_byte())
        }
        // What a `case` of Python captures.
        ("splat_pattern", None) if python => bind(block(), at, at.end_byte()),
        ("as_pattern" | "dotted_name", None)
            if (parent.kind() == "as_pattern" || parent.named_child_count() == 1)
                && way
                    .parent(parent)
                    .is_some_and(|p| matches!(p.kind(), "case_pattern" | "keyword_pattern")) =>
        {
            bind(block(), at, at.end_byte())
        }
        // `[f(x) for x in xs]`: used before it is bound.
        ("for_in_clause", Some("left")) => {
            let list = way.parent(parent);
            bind(list, at, list.map_or(0, |list| list.start_byte()))
        }
        ("closure_parameters" | "parameters" | "lambda_parameters" | "formal_parameters", _)
        | ("arrow_function", Some("parameter"))
        | (
            "parameter"
            | "default_parameter"
            | "typed_default_parameter"
            | "required_parameter"
            | "optional_parameter"
            | "parameter_declaration"
            | "variadic_parameter_declaration"
            | "optional_parameter_declaration",
            Some("pattern" | "name" | "declarator"),
        ) => bind(
            way.above(at).find(|n| callable(*n) || signature(*n)),
            if parent.kind().ends_with("parameters") || parent.kind() == "arrow_function" {
                at
            } else {
                parent
            },
            at.end_byte(),
        ),
        ("type_parameter" | "const_parameter", Some("name"))
        | (
            "type_parameter_declaration"
            | "variadic_type_parameter_declaration"
            | "optional_type_parameter_declaration",
            Some("name") | None,
        ) => {
            let of = way.above(parent).nth(1);
            bind(of, parent, parent.start_byte())
        }
        _ => Role::Use,
    }
}

/// What has parameters and no body.
fn signature(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_signature_item"
            | "function_signature"
            | "method_signature"
            | "abstract_method_signature"
            | "method_elem"
            | "function_type"
            | "declaration"
            | "field_declaration"
            | "type_definition"
            | "template_declaration"
    )
}

/// What ends the life of a variable declared in it. Python's live to the end of the function.
fn scope(node: Node, family: Option<&str>) -> bool {
    callable(node)
        || (family != Some("Python")
            && matches!(
                node.kind(),
                "block"
                    | "statement_block"
                    | "compound_statement"
                    | "match_arm"
                    | "if_expression"
                    | "if_statement"
                    | "while_expression"
                    | "for_expression"
                    | "for_statement"
                    | "for_in_statement"
                    | "expression_case"
                    | "type_case"
                    | "communication_case"
                    | "default_case"
                    | "switch_case"
            ))
}

/// The statement a definition is the whole of, with its decorators, `template` or `export`.
fn whole<'t>(way: &Way<'t>, node: Node<'t>) -> Node<'t> {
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
