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
INLINE_MODULE = re.compile(ATTRIBUTES + VISIBILITY + r"\bmod\s+\w+\s*\{")
PATH = re.compile(r'\bpath\s*=\s*"([^"]+)"')
INCLUDE = re.compile(r"\binclude!\s*\(([^)]*)\)")
INCLUDED = re.compile(r'"([^"]+\.rs)"')
# Only what a normal build leaves out: `any(test, ...)` and `not(test)` stay production.
TEST_ONLY = re.compile(r"#\[\s*cfg\s*\(\s*(?:test\s*\)|all\s*\((?:[^\]]*[(,\s])?test\s*[,)])")
NEGATED = re.compile(r"\b(?:not|any)\s*\([^)]*\btest\b")
TEST_NAME = re.compile(r"(?:^|/)(?:\w+_)?tests(?:_\w+)?(?:\.rs$|/)")


def test_only(attributes):
    return bool(TEST_ONLY.search(attributes)) and not NEGATED.search(attributes)


def test_spans(code, block_end):
    """Spans of inline `#[cfg(test)] mod name { .. }` blocks in masked code."""
    return [(match.start(), block_end(code, match.end() - 1))
            for match in INLINE_MODULE.finditer(code) if test_only(match.group(1))]


def module_tree(sources, codes, crates):
    """{path: Place} for the files reached from the crate roots present in `sources`."""
    places = {}
    pending = [(crate["root"], crate["name"], bool(crate.get("test")))
               for crate in crates if crate["root"] in sources]
    while pending:
        path, module, test = pending.pop()
        # Reached twice (two crates or cfg branches): production wins.
        if path in places and (test or not places[path].test):
            continue
        places[path] = Place(module, test)
        folder, name = posixpath.split(path)
        nested = folder if name in ("mod.rs", "lib.rs", "main.rs") else path[:-len(".rs")]
        for match in FILE_MODULE.finditer(codes[path]):
            # Literals are blanked in the masked code; offsets are the source's.
            placed = PATH.search(sources[path][match.start(1):match.end(1)])
            child = match.group(2)
            candidates = ([posixpath.normpath(posixpath.join(folder, placed.group(1)))] if placed else
                          [f"{nested}/{child}.rs", f"{nested}/{child}/mod.rs"])
            for candidate in candidates:
                if candidate in sources:
                    pending.append((candidate, f"{module}::{child}", test or test_only(match.group(1))))
                    break
        for match in INCLUDE.finditer(codes[path]):
            included = INCLUDED.search(sources[path][match.start(1):match.end(1)])
            target = included and posixpath.normpath(posixpath.join(folder, included.group(1)))
            if target in sources:
                pending.append((target, module, test))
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
