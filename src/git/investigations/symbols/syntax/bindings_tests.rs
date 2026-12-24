//! Which variable an occurrence is, in the shapes that are easy to get wrong, and the members
//! that are assigned rather than declared.
use super::super::super::navigate::Kind;
use super::{Found, scan};

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn scanned(path: &str, text: &str, name: &str) -> Result<Found, &'static str> {
    scan(path, text, name, &|| true).ok_or("parsed")
}

/// For each local, the line it is bound on and the lines of the rest of its occurrences.
fn locals(found: &Found) -> Vec<(usize, Vec<usize>)> {
    let uses = |i| {
        let uses = found.uses.iter().filter(move |u| u.local == Some(i));
        uses.map(|u| u.reference.line).collect()
    };
    let bound = found.locals.iter().enumerate();
    bound.map(|(i, l)| (l.definition.line, uses(i))).collect()
}

/// The lines of the uses that are no local's.
fn free(found: &Found) -> Vec<usize> {
    let uses = found.uses.iter().filter(|u| u.local.is_none());
    uses.map(|u| u.reference.line).collect()
}

fn defined(found: &Found) -> Vec<(Kind, &str, usize)> {
    let all = found.definitions.iter();
    all.map(|d| (d.kind, d.qualified.as_str(), d.line))
        .collect()
}

#[test]
fn a_variable_bound_again_is_the_same_one() -> Outcome {
    let python = "\
def run(a):
    x = None
    if a:
        x = 1
    return [x for x in a] + x

def count():
    global x
    x = 2
";
    let found = scanned("a.py", python, "x")?;
    // The comprehension has one of its own; `global` makes it the module's.
    assert_eq!(locals(&found), [(2, vec![4, 5]), (5, vec![5])]);
    assert_eq!(free(&found), [8, 9]);

    let go = "\
package a
func f(err error) {
\ta, err := g()
\tb, err := g()
\tif c, err := g(); err != nil { use(a, b, c) }
\tuse(err)
}
";
    let found = scanned("a.go", go, "err")?;
    assert_eq!(locals(&found), [(2, vec![3, 4, 6]), (5, vec![5])]);
    // Another variable of the same name, in Rust.
    let rust = "fn f(x: u8) {\n    let x = x + 1;\n    x;\n}\n";
    let found = scanned("a.rs", rust, "x")?;
    assert_eq!(locals(&found), [(1, vec![2]), (2, vec![3])]);
    Ok(())
}

#[test]
fn every_way_to_bind_a_variable_is_known() -> Outcome {
    for (path, text, bound) in [
        (
            "guard.rs",
            "fn f(a: A) {\n match a {\n Some(x) if x > 1 => x,\n _ => 0 };\n}",
            (3, vec![3, 3]),
        ),
        (
            "switch.go",
            "package a\nfunc f(v any) {\n switch x := v.(type) {\n case int: g(x)\n }\n}",
            (3, vec![4]),
        ),
        (
            "receive.go",
            "package a\nfunc f() {\n select {\n case x := <-ch: g(x)\n }\n}",
            (4, vec![4]),
        ),
        (
            "generic.go",
            "package a\nfunc f[x any](a x) x {\n return a\n}",
            (2, vec![2, 2]),
        ),
        (
            "template.cpp",
            "template <typename x>\nx f(x a) { return a; }",
            (1, vec![2, 2]),
        ),
        (
            "pair.cpp",
            "int f() {\n auto [x, y] = g();\n return x;\n}",
            (2, vec![3]),
        ),
        // Not a function declared there.
        (
            "guard.cpp",
            "void f() {\n std::lock_guard<std::mutex> x(mu);\n x.unlock();\n}",
            (2, vec![3]),
        ),
        // What it is made with is no type.
        (
            "make.cpp",
            "void f(int x) {\n Widget w(x);\n g(x);\n}",
            (1, vec![2, 3]),
        ),
        (
            "case.py",
            "def f(a):\n    match a:\n        case [1, x]:\n            return x\n",
            (3, vec![4]),
        ),
        (
            "as.py",
            "def f(a):\n    match a:\n        case A() as x:\n            return x\n",
            (3, vec![4]),
        ),
        (
            "later.js",
            "function f() {\n const g = () => x;\n const x = 1;\n return g;\n}",
            (3, vec![2]),
        ),
    ] {
        let found = scanned(path, text, "x")?;
        assert_eq!(locals(&found), [bound], "{path}: {:?}", free(&found));
        assert!(
            free(&found).is_empty() && found.definitions.is_empty(),
            "{path}"
        );
    }
    // What `with` opens is no name bound.
    let found = scanned("a.py", "def f():\n    with x as y:\n        pass\n", "x")?;
    assert_eq!((locals(&found), free(&found)), (vec![], vec![2]));
    Ok(())
}

#[test]
fn keys_labels_and_lifetimes_are_not_the_variable() -> Outcome {
    let go = "\
package a
func f(x string) *S {
\tm := map[string]int{x: 1}
\treturn &S{x: x, m: m}
}
";
    let found = scanned("a.go", go, "x")?;
    assert_eq!(locals(&found), [(2, vec![3, 4])]);
    assert_eq!(free(&found), [4], "the field");

    let rust = "fn f<'x>(x: &'x str) { 'x: loop { break 'x; } x; }";
    let found = scanned("a.rs", rust, "x")?;
    assert_eq!(locals(&found), [(1, vec![1])]);
    assert_eq!(found.not_names, [(1, 0), (1, 2), (1, 3), (1, 4)]);
    let c = "void f(int x) { goto x; x: g(x); }";
    let found = scanned("a.c", c, "x")?;
    assert_eq!(locals(&found), [(1, vec![1])]);
    assert_eq!(found.not_names.len(), 2);
    Ok(())
}

#[test]
fn members_assigned_are_defined_where_they_are_first() -> Outcome {
    let python = "\
class Sum:
    def __init__(self, total):
        self.total = total
    def add(self, n):
        self.total = self.total + n
";
    let found = scanned("a.py", python, "total")?;
    assert_eq!(defined(&found), [(Kind::Field, "Sum::total", 3)]);
    assert_eq!(
        (locals(&found), free(&found)),
        (vec![(2, vec![3])], vec![5, 5])
    );

    let script = "\
class A { constructor(private readonly total: S, b) { this.total.run(); b.total = 1; } }
class B { constructor() { this.total = 1; } }
exports.total = function () {};
C.prototype.total = () => 1;
";
    let found = scanned("a.ts", script, "total")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Field, "A::total", 1),
            (Kind::Field, "B::total", 2),
            (Kind::Function, "total", 3),
            (Kind::Function, "C::total", 4),
        ]
    );
    assert_eq!(free(&found), [1, 1]);

    // Declared as well: that is the definition.
    let bound = "\
class A {
  constructor() { this.run = this.run.bind(this); }
  run() {}
}
";
    let found = scanned("a.js", bound, "run")?;
    assert_eq!(defined(&found), [(Kind::Function, "A::run", 3)]);
    assert_eq!(free(&found), [2, 2]);
    // A function that returns a pointer to one is a function.
    let text = "void (*pick(int s, void (*other)(int)))(int) { return other; }\n";
    let found = scanned("a.c", text, "pick")?;
    assert_eq!(defined(&found), [(Kind::Function, "pick", 1)]);
    Ok(())
}

#[test]
fn a_header_of_cpp_is_not_read_as_c() -> Outcome {
    let text = "#pragma once\nclass File {\npublic:\n  int read();\n};\n";
    assert_eq!(
        defined(&scanned("a.h", text, "File")?),
        [(Kind::Type, "File", 2)]
    );
    let read = scanned("a.h", text, "read")?;
    assert_eq!(defined(&read), [(Kind::Declaration, "File::read", 4)]);
    let c = "/* a class of */\nstruct File { int new; };\nint new(void);\n";
    let found = scanned("a.h", c, "new")?;
    assert_eq!(found.definitions.len(), 2);
    assert!(!found.broken);
    Ok(())
}

#[test]
fn a_name_is_not_bound_yet_or_any_more() -> Outcome {
    for (path, text, bound, elsewhere) in [
        // The type and the default are of what is around the function.
        (
            "type.go",
            "package a\nfunc f(x x) *x {\n return g(x)\n}",
            vec![(2, vec![3])],
            vec![2, 2],
        ),
        (
            "default.py",
            "def f(\n  x: x = x\n) -> x:\n  return x\n",
            vec![(2, vec![4])],
            vec![2, 2, 3],
        ),
        // What is gone through or looked at is the variable before.
        (
            "for.rs",
            "fn f(x: A) {\n for x in x.iter() {\n  g(x) }\n x }",
            vec![(1, vec![2, 4]), (2, vec![3])],
            vec![],
        ),
        (
            "for.go",
            "package a\nfunc f(x A) {\n for _, x := range x.kids {\n  g(x) }\n}",
            vec![(2, vec![3]), (3, vec![4])],
            vec![],
        ),
        (
            "type_switch.go",
            "package a\nfunc f(x any) {\n switch x := x.(type) {\n case int: g(x) }\n}",
            vec![(2, vec![3]), (3, vec![4])],
            vec![],
        ),
        (
            "for.cpp",
            "void f(A x) {\n for (auto x : x.kids) {\n  g(x); }\n}",
            vec![(1, vec![2]), (2, vec![3])],
            vec![],
        ),
        // After the statement, or in its `else`, it is the one before again.
        (
            "else.rs",
            "fn f(x: A) {\n if let Some(x) = x.up() {\n  g(x) } else {\n  h(x) }\n}",
            vec![(1, vec![2, 4]), (2, vec![3])],
            vec![],
        ),
        (
            "catch.cpp",
            "void f(A x) {\n try {} catch (E& x) {\n  g(x); }\n h(x);\n}",
            vec![(1, vec![4]), (2, vec![3])],
            vec![],
        ),
        (
            "while.cpp",
            "void f(A x) {\n while (auto x = g()) {\n  h(x); }\n h(x);\n}",
            vec![(1, vec![4]), (2, vec![3])],
            vec![],
        ),
        (
            "default.js",
            "function f(x) {\n switch (a) { default: const x = 1;\n  g(x); }\n return x;\n}",
            vec![(1, vec![4]), (2, vec![3])],
            vec![],
        ),
    ] {
        let found = scanned(path, text, "x")?;
        assert_eq!(locals(&found), bound, "{path}");
        assert_eq!(free(&found), elsewhere, "{path}");
    }
    Ok(())
}

#[test]
fn python_s_own_scopes_are_kept_apart() -> Outcome {
    let declared = "\
x = 0
def outer(x):
    def inner():
        global x
        return x
    return x
";
    let found = scanned("a.py", declared, "x")?;
    assert_eq!(locals(&found), [(2, vec![6])]);
    assert_eq!(free(&found), [4, 5]);
    let nonlocal = declared.replace("global", "nonlocal");
    let found = scanned("a.py", &nonlocal, "x")?;
    assert_eq!(locals(&found), [(2, vec![4, 5, 6])]);

    // The class's, not the function's.
    let class = "x = 0\ndef make():\n    class C:\n        x = 1\n    return x\n";
    let found = scanned("a.py", class, "x")?;
    assert_eq!(
        defined(&found),
        [(Kind::Variable, "x", 1), (Kind::Variable, "make::C::x", 4)]
    );
    assert_eq!((locals(&found), free(&found)), (vec![], vec![5]));

    // The first iterable is of what is around the list, a second one is not.
    let list = "def f(x):\n  return [\n   x\n   for x in\n   x\n   for y in\n   x]\n";
    let found = scanned("a.py", list, "x")?;
    assert_eq!(locals(&found), [(1, vec![5]), (4, vec![3, 7])]);
    Ok(())
}

#[test]
fn one_variable_is_not_two() -> Outcome {
    for (path, text, bound) in [
        // Either side of `|` binds it.
        (
            "or.rs",
            "fn f(k: K) {\n match k { K::A(x) |\n K::B(x) =>\n g(x) }\n}",
            (2, vec![3, 4]),
        ),
        // Assigned, not declared.
        (
            "in.js",
            "function f(o) {\n let x;\n for (x in o) {}\n return x;\n}",
            (2, vec![3, 4]),
        ),
        (
            "var.js",
            "function f(o) {\n for (var x in o) {}\n return x;\n}",
            (2, vec![3]),
        ),
        (
            "tuple.py",
            "def f(a):\n  with a as (x, y):\n    pass\n  return x\n",
            (2, vec![4]),
        ),
    ] {
        let found = scanned(path, text, "x")?;
        assert_eq!(locals(&found), [bound], "{path}");
        assert!(free(&found).is_empty(), "{path}");
    }
    // Parameters of a type, in every place that has them.
    for (path, text, bound) in [
        (
            "size.rs",
            "fn f<const N: usize>(\n a: [u8; N]) -> A<N> {\n N }",
            (1, vec![2, 2, 3]),
        ),
        (
            "size.cpp",
            "template <int N>\nstruct A { Buf<N> a;\n int b[N]; };",
            (1, vec![2, 3]),
        ),
        (
            "receiver.go",
            "package a\nfunc (s *Stack[N]) Pop() N {\n var n N\n return n\n}",
            (2, vec![2, 3]),
        ),
    ] {
        let found = scanned(path, text, "N")?;
        assert_eq!(locals(&found), [bound], "{path}");
        assert!(free(&found).is_empty(), "{path}");
    }
    Ok(())
}

/// Each occurrence is looked up once, not once for each of its siblings; long lines are not
/// copied for each name on them.
#[test]
fn long_tables_and_minified_code_stay_cheap() -> Outcome {
    let table = "x, 1, 2, 3, 4, 5, 6, 7, 8, 9,\n".repeat(3000);
    let text = format!("static const int t[] = {{\n{table}}};\n");
    let found = scanned("a.c", &text, "x")?;
    assert_eq!((found.uses.len(), found.unseen), (2000, 1000));

    let code = "function f(e,t){var n=e+t;return n}".repeat(1500);
    let found = scanned("a.js", &code, "e")?;
    assert_eq!(found.locals.len(), 1000);
    let kept: usize = found.locals.iter().map(|l| l.definition.body.len()).sum();
    assert!(kept < code.len(), "{kept}");

    // As deep as a file under the limit nests: neither a stack overflow nor minutes.
    let deep = format!("int {}f(int x) {{ return x; }}\n", "*".repeat(200_000));
    let found = scanned("a.c", &deep, "x")?;
    assert_eq!(locals(&found), [(1, vec![1])]);
    Ok(())
}
