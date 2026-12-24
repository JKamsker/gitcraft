"""Which module, architecture domain and test scope each Rust file belongs to.

Pure functions over sources already read and masked by `architecture.py`. They follow `mod`
declarations lexically from the crate roots of `ci/arch-fitness/policy.json`, so a file placed
by `#[path]` gets the domain of its module, as the fitness gate gives it. A path outside that
tree (one that existed only in an older commit) falls back to the module its name implies.
"""

import collections
import posixpath
import re

Place = collections.namedtuple("Place", "module test")

ATTRIBUTES = r"((?:#\[[^\]]*\]\s*)*)"
VISIBILITY = r"(?:pub(?:\s*\([^)]*\))?\s+)?"
FILE_MODULE = re.compile(ATTRIBUTES + VISIBILITY + r"\bmod\s+(\w+)\s*;")
INLINE_MODULE = re.compile(ATTRIBUTES + VISIBILITY + r"\bmod\s+(\w+)\s*\{")
# Items that can hold functions.
ITEM = re.compile(ATTRIBUTES + VISIBILITY + r"(?:(?:default|const|async|unsafe|extern)\s+)*\b(?:fn|mod|impl|trait)\b")
PATH = re.compile(r'\bpath\s*=\s*"([^"]+)"')
INCLUDE = re.compile(r"\binclude!\s*\(([^)]*)\)")
INCLUDED = re.compile(r'"([^"]+\.rs)"')
# Only what a normal build leaves out: `any(test, ...)` and `not(test)` stay production.
TEST_ONLY = re.compile(r"#\[\s*cfg\s*\(\s*(?:test\s*\)|all\s*\((?:[^\]]*[(,\s])?test\s*[,)])")
NEGATED = re.compile(r"\b(?:not|any)\s*\([^)]*\btest\b")
FLAG = re.compile(r"#\[\s*cfg\s*\(\s*(not\s*\(\s*)?(\w+)\s*\)")
TEST_FN = re.compile(r"#\[\s*(?:\w+\s*::\s*)*test\s*[\](]")
TEST_NAME = re.compile(r"(?:^|/)(?:\w+_)?tests(?:_\w+)?(?:\.rs$|/)")


def test_only(attributes):
    return bool(TEST_ONLY.search(attributes)) and not NEGATED.search(attributes)


def boundary(code, at):
    """Offset of the `{` or `;` that ends the item header at `at`, past `[T; N]` and the like;
    the end of the code without one."""
    depth = 0
    for i in range(at, len(code)):
        if code[i] in "([":
            depth += 1
        elif code[i] in ")]":
            depth -= 1
        elif depth <= 0 and code[i] in "{;":
            return i
    return len(code)


def left_out(attributes, flags):
    """Whether a `#[cfg(flag)]` or `#[cfg(not(flag))]` contradicts the crate's fixed `flags`."""
    return any(bool(flags[flag]) == bool(negated)
               for negated, flag in FLAG.findall(attributes) if flag in flags)


def item_end(code, at, block_end):
    """Where the item whose keyword ends at `at` ends: its block, or the `;` it has instead."""
    body = boundary(code, at)
    return block_end(code, body) if code[body:body + 1] == "{" else body


def test_spans(code, block_end):
    """Spans of the items of masked code that only a test build has: `#[test]` functions, and
    functions, modules, impls and traits under `#[cfg(test)]`."""
    return [(match.start(), item_end(code, match.end(), block_end))
            for match in ITEM.finditer(code)
            if test_only(match.group(1)) or TEST_FN.search(match.group(1))]


# Where a declaration stands: `children` is the folder of its `mod name;` files, `paths` the one
# its `#[path]` starts from (they differ only at the top of a file such as `a.rs`).
Scope = collections.namedtuple("Scope", "module test children paths")


def scoped(scope, inline, at):
    """`scope` of a file narrowed by the `inline` modules around the offset `at`."""
    for start, end, name, test, placed in inline:
        if start < at < end:
            folder = posixpath.normpath(
                posixpath.join(scope.paths, placed) if placed else posixpath.join(scope.children, name))
            scope = Scope(f"{scope.module}::{name}", scope.test or test, folder, folder)
    return scope


def module_tree(sources, codes, crates, block_end):
    """{path: Place} for the files reached from the crate roots present in `sources`."""
    places = {}
    pending = []

    def reach(path, module, test, flags, children=None):
        folder = posixpath.dirname(path)
        pending.append((path, Scope(module, test, folder if children is None else children, folder), flags))

    for crate in crates:
        if crate["root"] in sources:
            reach(crate["root"], crate["name"], bool(crate.get("test")), crate.get("cfg", {}))
    while pending:
        path, top, flags = pending.pop()
        # Reached twice (two crates or cfg branches): production wins.
        if path in places and (top.test or not places[path].test):
            continue
        places[path] = Place(top.module, top.test)
        source, code = sources[path], codes[path]

        # Literals are blanked in the masked code; offsets are the source's.
        def placed_at(match):
            placed = PATH.search(source[match.start(1):match.end(1)])
            return placed and placed.group(1)

        # Outer before inner, as they start.
        inline = [(match.end() - 1, block_end(code, match.end() - 1), match.group(2),
                   test_only(match.group(1)), placed_at(match)) for match in INLINE_MODULE.finditer(code)]
        for match in FILE_MODULE.finditer(code):
            if left_out(match.group(1), flags):
                continue
            scope = scoped(top, inline, match.start(2))
            child = match.group(2)
            module, test = f"{scope.module}::{child}", scope.test or test_only(match.group(1))
            # A file named by `#[path]`, or `mod.rs`, has its children beside it.
            if placed := placed_at(match):
                found = [(posixpath.normpath(posixpath.join(scope.paths, placed)), None)]
            else:
                beside = posixpath.join(scope.children, child)
                found = [(beside + ".rs", beside), (beside + "/mod.rs", None)]
            for candidate, children in found:
                if candidate in sources:
                    reach(candidate, module, test, flags, children)
                    break
        for match in INCLUDE.finditer(code):
            included = INCLUDED.search(source[match.start(1):match.end(1)])
            target = included and posixpath.normpath(
                posixpath.join(posixpath.dirname(path), included.group(1)))
            if target in sources:
                scope = scoped(top, inline, match.start())
                reach(target, scope.module, scope.test, flags)
    return places


def implied_place(path):
    """The module a path's name implies, for files the current tree does not have."""
    module = None
    if path.startswith("src/"):
        parts = path[len("src/"):-len(".rs")].split("/")
        if parts[-1] in ("mod", "lib"):
            parts.pop()
        module = "::".join(["gitcraft", *parts])
    return Place(module, bool(TEST_NAME.search(path)))


class Domains:
    """The policy's domain of a file and whether it is a product feature."""

    def __init__(self, policy, places):
        self.places = places
        self.features = {name for name, domain in policy["domains"].items() if domain["layer"] == "features"}
        self.crates = {crate["name"]: crate["domain"] for crate in policy["crates"] if "domain" in crate}
        self.modules = {module: name for name, domain in policy["domains"].items()
                        for module in domain["modules"]}

    def place(self, path):
        return self.places.get(path) or implied_place(path)

    def of(self, path):
        """The domain of `path`, or None when the policy names no module above it."""
        module = self.place(path).module
        if module is None:
            return None
        if domain := self.modules.get("=" + module):
            return domain
        parts = module.split("::")
        for end in range(len(parts), 0, -1):
            if domain := self.modules.get("::".join(parts[:end])):
                return domain
        return self.crates.get(parts[0])
