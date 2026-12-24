//! Where a name that a function binds can be used: the parameters, variables and patterns of
//! each grammar, and the blocks they live in.
use super::roles::{Role, callable, whole};
use super::way::Way;
use super::{SCRIPT, source};
use tree_sitter::Node;

/// The local that `at`, an identifier or the pattern it is in, binds in `parent`, if any.
pub(super) fn local<'t>(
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
    if capital
        && parent.kind() != "const_parameter"
        && family == Some("Rust")
        && node.kind() != "type_identifier"
    {
        return Role::Use;
    }
    let (python, script, go) = (
        family == Some("Python"),
        family == Some(SCRIPT),
        family == Some("Go"),
    );
    let bind = |scope: Option<Node<'t>>, extent: Node<'t>, from: usize| {
        scope.map_or(Role::Use, |scope| {
            // Python's and JavaScript's are of the whole body, whichever line binds them; the
            // types and default values of the parameters are of what is around it.
            let whole = if python {
                Some(body(scope))
            } else {
                let hoisted = parent.kind() == "variable_declarator" || var(parent);
                (script && hoisted).then(|| scope.start_byte())
            };
            Role::Local {
                extent,
                scope,
                from: whole.unwrap_or(from),
                // In the condition of an `if let` it isn't bound for the `else`.
                to: scope
                    .child_by_field_name("consequence")
                    .filter(|_| scope.kind() == "if_expression")
                    .unwrap_or(scope)
                    .end_byte(),
                except: 0..0,
                same: python || go || script,
            }
        })
    };
    let block = || {
        let of_function = |n: Node| n.kind() == "variable_declaration";
        if script && way.above(at).take(2).any(of_function) {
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
        // `for (k in o)` assigns a variable that exists already.
        ("for_in_statement", Some("left")) if parent.child_by_field_name("kind").is_none() => {
            Role::Use
        }
        ("for_in_statement", Some("left")) if var(parent) => {
            let function = way.above(parent).find(|n| callable(*n));
            bind(function.or(Some(parent)), at, body(parent))
        }
        // What is gone through or looked at is worked out before.
        ("for_expression" | "for_in_statement" | "for_range_loop", Some(_))
            if matches!(field, Some("pattern" | "left" | "declarator")) =>
        {
            bind(Some(parent), at, body(parent))
        }
        ("type_switch_statement", Some("alias")) => {
            let value = parent.child_by_field_name("value");
            bind(Some(parent), at, value.unwrap_or(at).end_byte())
        }
        ("match_arm", Some("pattern")) | ("catch_clause", Some("parameter")) => {
            // The guard of a match arm is in its pattern, and may use the names bound.
            let guard = at.child_by_field_name("condition");
            let from = guard.map_or(at.end_byte(), |guard| guard.start_byte());
            bind(Some(parent), at, from)
        }
        ("for_statement" | "range_clause" | "receive_statement", Some("left")) if declares() => {
            bind(block(), at, parent.end_byte())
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
        // `[f(x) for x in xs]`: used before it is bound, but not in the first `xs`.
        ("for_in_clause", Some("left")) => {
            let list = way.parent(parent);
            let mut local = bind(list, at, 0);
            if let (Role::Local { except, .. }, Some(list)) = (&mut local, list) {
                *except = list
                    .children(&mut list.walk())
                    .find(|n| n.kind() == "for_in_clause")
                    .and_then(|first| first.child_by_field_name("right"))
                    .map_or(0..0, |first| first.byte_range());
            }
            local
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
        ) => {
            let of = way.above(at).find(|n| callable(*n) || signature(*n));
            let listed = parent.kind().ends_with("parameters");
            let extent = if listed || parent.kind() == "arrow_function" {
                at
            } else {
                parent
            };
            // In Go a parameter may be named as its type, or as another one's.
            let from = of.filter(|_| go).map_or(at.end_byte(), body);
            bind(of, extent, from)
        }
        // `func (s *Stack[T]) Pop() T`
        ("type_elem" | "type_arguments", _)
            if go && way.above(at).any(|n| way.field(n) == Some("receiver")) =>
        {
            let method = way.above(at).find(|n| n.kind() == "method_declaration");
            bind(method, at, at.end_byte())
        }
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

/// Where the body of a function or a loop starts; its end when it has none.
fn body(of: Node) -> usize {
    let body = of.child_by_field_name("body");
    body.map_or(of.end_byte(), |body| body.start_byte())
}

/// `for (var k in o)`: a variable of the function.
fn var(of: Node) -> bool {
    of.child_by_field_name("kind")
        .is_some_and(|k| k.kind() == "var")
}

/// Whether it is a value given where a type is: `N` of `const N: usize` or `template <int N>`.
/// The grammars read `Buf<N>` as if it were a type.
pub(super) fn value_parameter(way: &Way) -> bool {
    let mut above = way.above(way.end());
    above.next().is_some_and(|p| {
        p.kind() == "const_parameter"
            || p.kind().ends_with("parameter_declaration")
                && above
                    .next()
                    .is_some_and(|l| l.kind() == "template_parameter_list")
    })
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
            // `catch (Error& e)` has one.
            | "catch_clause"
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
                    | "switch_body"
                    | "while_statement"
                    | "switch_statement"
                    | "expression_switch_statement"
            ))
}
