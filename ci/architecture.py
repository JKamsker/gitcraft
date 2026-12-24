#!/usr/bin/env python3
"""Reproducible, advisory architecture metrics using only Python and Git.

This is a lexical survey, not a Rust parser. See docs/architecture.md for scope
and limitations. Its lexical scores remain advisory. The separate mandatory
full-tree physical line gate is ci/rust_file_size.py (issue #198).
"""

import argparse
import codecs
import collections
import functools
import json
import re
import statistics
import subprocess
from pathlib import Path

import rust_modules


def git(*args, input=None):
    return subprocess.check_output(["git", *args], input=input)


@functools.lru_cache(maxsize=None)  # the endpoint and most trend blobs are read more than once
def mask(source):
    """Blank comments and literals, preserving offsets/newlines (including raw strings)."""
    pattern = re.compile(
        r'//[^\n]*|/\*|(?:br|cr|r)(\#*)"|(?:b|c)?"|'
        r"(?:b)?'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|[^\n])|[^'\\\n])'"
    )
    out = list(source)
    at = 0
    while match := pattern.search(source, at):
        start, end = match.span()
        text = match.group()
        if text == "/*":
            depth = 1
            while depth and end < len(source):
                nested = re.search(r"/\*|\*/", source[end:])
                if not nested:
                    end = len(source)
                    break
                depth += 1 if nested.group() == "/*" else -1
                end += nested.end()
        elif text.endswith('"') and not text.startswith("//"):
            if match.group(1) is not None:
                closing = '"' + match.group(1)
                close = source.find(closing, end)
                end = len(source) if close < 0 else close + len(closing)
            else:
                literal = re.match(r'(?:\\[\s\S]|[^"\\])*"', source[end:])
                end = end + literal.end() if literal else len(source)
        for i in range(start, end):
            if out[i] != "\n":
                out[i] = " "
        at = end
    return "".join(out)


def block_end(code, start):
    depth = 0
    for i in range(start, len(code)):
        if code[i] == "{":
            depth += 1
        elif code[i] == "}":
            depth -= 1
            if depth == 0:
                return i + 1
    return len(code)


def declarations(code, kind):
    for match in re.finditer(r"\b" + kind + r"\s+(\w+)", code):
        start = match.start()
        # A trait declaration ends at ';'; don't assign it the next method's body.
        body = rust_modules.boundary(code, match.end())
        if body == len(code) or code[body] == ";":
            continue
        end = block_end(code, body)
        yield {
            "name": match.group(1),
            "line": code.count("\n", 0, start) + 1,
            "lines": code.count("\n", start, end) + 1,
            "body": code[body + 1:end - 1],
            "start": start,
        }


def named_fields(body):
    """Top-level named fields; generic/type braces and attributes may nest."""
    fields = []
    depth = 0
    for line in body.splitlines():
        if depth == 0:
            field = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:(?!:)", line)
            if field:
                fields.append(field.group(1))
        depth += sum(line.count(c) for c in "{([")
        depth -= sum(line.count(c) for c in "})]")
    return fields


def source_metrics(path, source):
    code = mask(source)
    functions = []
    for decl in declarations(code, "fn"):
        body = decl.pop("body")
        del decl["start"]
        # A deliberately simple branching indicator, not cyclomatic/cognitive complexity.
        decl["branch_tokens"] = len(re.findall(r"\b(?:if|for|while|loop|match)\b|&&|\|\||\?", body))
        functions.append({"path": path, **decl})
    structs = []
    for decl in declarations(code, "struct"):
        body = decl.pop("body")
        del decl["start"]
        structs.append({"path": path, **decl, "fields": named_fields(body)})
    return code, functions, structs


# The change-amplification chain of #178: RepoTab fields -> constructor -> Action -> apply.
CENTRAL = ("repo_tab_fields", "constructor", "action", "dispatcher")
TAB_IMPL = re.compile(r"\bimpl\s+(?:\w+\s*::\s*)*RepoTab\s*\{")


def central_declarations(code):
    """Central declarations in one masked file, found by name, not by path.

    `RepoTab`'s fields are its struct; constructor and dispatcher are `new_deferred`
    and `apply` declared directly in an inherent `impl RepoTab` block (not nested in
    another method). Every `enum Action` is a candidate; `locate` picks the root one.
    """
    found = {kind: [] for kind in CENTRAL}
    if "RepoTab" not in code and "Action" not in code:
        return found
    found["repo_tab_fields"] = [d for d in declarations(code, "struct") if d["name"] == "RepoTab"]
    found["action"] = [d for d in declarations(code, "enum") if d["name"] == "Action"]
    blocks = []
    for match in TAB_IMPL.finditer(code):
        blocks.append((match.end() - 1, block_end(code, match.end() - 1)))
    if blocks:
        for decl in declarations(code, "fn"):
            kind = {"new_deferred": "constructor", "apply": "dispatcher"}.get(decl["name"])
            if kind and any(open_ < decl["start"] < end
                            and code.count("{", open_ + 1, decl["start"])
                            == code.count("}", open_ + 1, decl["start"])
                            for open_, end in blocks):
                found[kind].append(decl)
    return found


def nearest(paths, anchor):
    """The paths sharing the most leading directories with `anchor`, best first."""
    def shared(path):
        a, b = Path(path).parent.parts, Path(anchor).parent.parts
        return next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
    if not paths:
        return []
    best = max(shared(p) for p in paths)
    return sorted(p for p in paths if shared(p) == best)


def locate(codes):
    """Each central declaration's (path, declaration) in a tree, wherever it moved.

    The root `Action` is the `enum Action` nearest to `RepoTab` (other modules have
    private or unrelated `Action` enums). Missing or ambiguous declarations fail.
    """
    found = {kind: [] for kind in CENTRAL}
    for path, code in codes.items():
        for kind, decls in central_declarations(code).items():
            found[kind].extend((path, decl) for decl in decls)
    for kind in ("repo_tab_fields", "constructor", "dispatcher"):
        if len(found[kind]) != 1:
            raise ValueError(f"Expected one {kind} declaration; found {len(found[kind])}: "
                             f"{sorted(path for path, _ in found[kind])!r}")
    tab_path = found["repo_tab_fields"][0][0]
    best = nearest([path for path, _ in found["action"]], tab_path)
    candidates = [item for item in found["action"] if item[0] in best]
    if len(candidates) != 1:
        raise ValueError(f"Expected one Action enum nearest {tab_path}; found {len(candidates)}: "
                         f"{sorted(path for path, _ in candidates)!r}")
    found["action"] = candidates
    return {kind: items[0] for kind, items in found.items()}


def read_blobs(oids):
    """Raw blob bytes by object ID, read in one batch (no checkout or filters)."""
    oids = list(dict.fromkeys(oids))
    if not oids:
        return {}
    data = git("cat-file", "--batch", input="".join(f"{oid}\n" for oid in oids).encode())
    blobs = {}
    offset = 0
    for oid in oids:
        end = data.index(b"\n", offset)
        header = data[offset:end].split()
        if len(header) != 3 or header[0].decode() != oid or header[1] != b"blob":
            raise ValueError(f"Unexpected Git object {oid}")
        offset = end + 1
        size = int(header[2])
        blobs[oid] = data[offset:offset + size]
        offset += size + 1
    return blobs


def rust_blobs(revision):
    """{path: object ID} of the surveyed Rust files at `revision`."""
    entries = {}
    for entry in git("ls-tree", "-rz", "--full-tree", revision, "--", "src", "crates").split(b"\0"):
        if not entry:
            continue
        metadata, path = entry.split(b"\t", 1)
        mode, kind, oid = metadata.split()
        if mode in (b"100644", b"100755") and kind == b"blob" and path.endswith(b".rs"):
            entries[path.decode("utf-8")] = oid.decode()
    return entries


def sources_at(revision):
    # Read raw blobs, not an archive: export-ignore/export-subst must not change
    # the source being measured. Object IDs also handle paths with spaces/newlines.
    entries = rust_blobs(revision)
    blobs = read_blobs(entries.values())
    return {path: blobs[oid].decode("utf-8") for path, oid in entries.items()}


# Pinned so local diff configuration cannot change history results.
DIFF_OPTIONS = ("--no-renames", "--diff-algorithm=myers", "--no-ext-diff", "--no-textconv")


def history(revision, count):
    log = git("-c", "core.quotePath=true", "log", "--first-parent", "--diff-merges=first-parent",
              *DIFF_OPTIONS, "--no-show-signature", f"-{count}", "--format=COMMIT %H", "--numstat",
              revision, "--").decode("utf-8")
    churn = collections.defaultdict(lambda: {"commits": 0, "added": 0, "deleted": 0})
    commits = []
    sizes = []
    for line in log.splitlines():
        if line.startswith("COMMIT "):
            commits.append(line.split()[1])
            sizes.append(0)
        elif match := re.fullmatch(r"(\d+)\t(\d+)\t(.+)", line):
            added, deleted, path = match.groups()
            item = churn[path]
            item["commits"] += 1
            item["added"] += int(added)
            item["deleted"] += int(deleted)
            sizes[-1] += 1
    return {
        "commits_newest_first": commits,
        "median_text_files_per_commit": statistics.median(sizes) if sizes else 0,
        "files": dict(sorted(churn.items())),
    }


def first_parent_commits(revision, count):
    """(commit, first parent or None) for the surveyed window, newest first."""
    log = git("log", "--first-parent", "--no-show-signature", f"-{count}", "--format=%H %P",
              revision, "--").decode()
    pairs = [tuple((line.split() + [None])[:2]) for line in log.splitlines()]
    # The oldest commit of a shallow clone has no parent there: it would count as one huge change.
    if any(parent is None for _, parent in pairs) and git("rev-parse", "--is-shallow-repository").strip() == b"true":
        raise SystemExit("architecture: the surveyed history is cut off; run `git fetch --unshallow` first")
    return pairs


def diff_path(raw, prefix):
    if raw.endswith("\t"):  # Git appends a tab to names containing spaces.
        raw = raw[:-1]
    if raw == "/dev/null":
        return None
    if raw.startswith('"'):
        raw = codecs.escape_decode(raw[1:-1].encode("ascii"))[0].decode("utf-8")
    return raw[len(prefix):] if raw.startswith(prefix) else raw


HUNK = re.compile(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")


def patches(pairs):
    """Changed Rust files per commit against its first parent: paths, blobs, changed line ranges."""
    if not pairs:
        return {}
    stdin = "".join(f"{commit} {parent}\n" if parent else f"{commit}\n" for commit, parent in pairs)
    text = git("-c", "core.quotePath=true", "diff-tree", "--stdin", "--root", "-r", "-p", "-U0",
               "--inter-hunk-context=0", "--full-index", "--src-prefix=a/", "--dst-prefix=b/",
               *DIFF_OPTIONS, "--format=COMMIT %H", "--", "*.rs",
               input=stdin.encode()).decode("utf-8", "replace")
    out = {}
    files = current = None
    old_left = new_left = 0
    for line in text.split("\n"):
        if old_left or new_left:  # hunk body: content may look like a header
            if line.startswith("-"):
                old_left -= 1
            elif line.startswith("+"):
                new_left -= 1
            continue
        if line.startswith("COMMIT "):
            files = out.setdefault(line.split()[1], [])
            current = None
        elif line.startswith("diff --git ") and files is not None:
            current = {"old": None, "new": None, "old_oid": None, "new_oid": None,
                       "old_ranges": [], "new_ranges": []}
            files.append(current)
        elif current is None:
            continue
        elif line.startswith("index "):
            current["old_oid"], current["new_oid"] = line.split()[1].split("..")
        elif line.startswith("--- "):
            current["old"] = diff_path(line[4:], "a/")
        elif line.startswith("+++ "):
            current["new"] = diff_path(line[4:], "b/")
        elif hunk := HUNK.match(line):
            old_start, old_left, new_start, new_left = (
                int(value) if value is not None else 1 for value in hunk.groups())
            if old_left:
                current["old_ranges"].append((old_start, old_start + old_left - 1))
            if new_left:
                current["new_ranges"].append((new_start, new_start + new_left - 1))
    return out


def overlaps(ranges, spans):
    return any(a <= end and start <= b for a, b in ranges for start, end in spans)


def tally(touched, commits):
    counts = {kind: sum(kind in kinds for kinds in touched) for kind in CENTRAL}
    counts["any"] = sum(bool(kinds) for kinds in touched)
    return {
        "newest": commits[0],
        "oldest": commits[-1],
        "commits": len(touched),
        "touches": counts,
        "shares": {kind: round(n / len(touched), 4) for kind, n in counts.items()},
    }


def amplification(revision, count, endpoint, windows):
    """Which surveyed commits changed a central declaration, following it across files.

    Each declaration is followed backwards from its location at `revision`. A commit
    touches it when a changed line (first-parent diff, -U0, no rename detection) falls
    inside its span on either side. When it is absent from the same path before the
    commit, it moved: the nearest changed file that lost such a declaration is
    followed (equally near sources fail); with none, it was created by the commit.
    """
    pairs = first_parent_commits(revision, count)
    diffs = patches(pairs)
    spans = {}

    def load(oids):
        missing = [oid for oid in oids if oid and oid.strip("0") and oid not in spans]
        for oid, data in read_blobs(missing).items():
            if b"RepoTab" not in data and b"Action" not in data:
                spans[oid] = {kind: [] for kind in CENTRAL}
                continue
            found = central_declarations(mask(data.decode("utf-8", "replace")))
            spans[oid] = {kind: [(d["line"], d["line"] + d["lines"] - 1) for d in decls]
                          for kind, decls in found.items()}

    def at(oid, kind):
        return spans.get(oid, {}).get(kind, [])

    location = {kind: path for kind, (path, _) in endpoint.items()}
    held = {kind: [] for kind in CENTRAL}
    touched = []
    for commit, _ in pairs:
        files = diffs.get(commit, [])
        after = {f["new"]: f for f in files if f["new"]}
        before = {f["old"]: f for f in files if f["old"]}
        load([after[p]["new_oid"] for p in location.values() if p in after]
             + [before[p]["old_oid"] for p in location.values() if p in before])
        kinds = set()
        for kind in CENTRAL:
            path = location[kind]
            if path is None:
                continue
            if path not in held[kind]:
                held[kind].append(path)
            change = after.get(path)
            if change is None:
                continue  # file unchanged: same declaration in the parent
            if overlaps(change["new_ranges"], at(change["new_oid"], kind)):
                kinds.add(kind)
            prior = before.get(path)
            if prior is None or not at(prior["old_oid"], kind):
                # Moved here: only a file that lost such a declaration can be the source.
                load([f["old_oid"] for f in before.values()]
                     + [after[p]["new_oid"] for p in before if p in after])
                sources = [p for p, f in before.items() if at(f["old_oid"], kind)
                           and len(at(after[p]["new_oid"] if p in after else None, kind))
                           < len(at(f["old_oid"], kind))]
                best = nearest(sources, path)
                if len(best) > 1:
                    raise ValueError(f"{commit}: {kind} at {path} moved from one of {best!r}")
                prior = before[best[0]] if best else None
            if prior is not None and overlaps(prior["old_ranges"], at(prior["old_oid"], kind)):
                kinds.add(kind)
            location[kind] = prior["old"] if prior else None
            if location[kind] is not None and location[kind] not in held[kind]:
                held[kind].append(location[kind])
        touched.append(kinds)
    commits = [commit for commit, _ in pairs]
    size = len(pairs) // windows
    return {
        "locations": held,
        "overall": tally(touched, commits) if pairs else None,
        "window_commits": size,
        "windows": [tally(touched[i * size:(i + 1) * size], commits[i * size:(i + 1) * size])
                    for i in range(windows)] if size else [],
        "touching_commits": {commit: [kind for kind in CENTRAL if kind in kinds]
                             for commit, kinds in zip(commits, touched) if kinds},
    }


def changed_paths(pairs):
    """Every path (any file type) each commit changed against its first parent; a move is two paths."""
    if not pairs:
        return {}
    stdin = "".join(f"{commit} {parent}\n" if parent else f"{commit}\n" for commit, parent in pairs)
    text = git("-c", "core.quotePath=true", "diff-tree", "--stdin", "--root", "-r", "--name-only",
               *DIFF_OPTIONS, "--format=COMMIT %H", input=stdin.encode()).decode("utf-8")
    out = {}
    paths = None
    for line in text.splitlines():
        if line.startswith("COMMIT "):
            paths = out.setdefault(line.split()[1], [])
        elif line:
            paths.append(diff_path(line, ""))
    return out


def is_rust_source(path):
    return path.endswith(".rs") and path.startswith(("src/", "crates/"))


def feature_change(paths, domains):
    """What a commit's production Rust says about its scope, or None when it changes no feature."""
    production = [p for p in paths if is_rust_source(p) and not domains.place(p).test]
    owners = {p: domains.of(p) for p in production}
    features = sorted({owner for owner in owners.values() if owner in domains.features})
    if not features:
        return None
    change = {"features": features, "files": len(paths), "production_files": len(production)}
    if len(features) == 1:
        change["outside_files"] = sum(owner != features[0] for owner in owners.values())
    return change


def share(part, whole):
    return round(part / whole, 4) if whole else None


def isolation_tally(commits, changes):
    found = [changes[commit] for commit in commits if commit in changes]
    isolated = [change for change in found if len(change["features"]) == 1]

    def median(key):
        return statistics.median(change[key] for change in isolated) if isolated else None

    return {
        "newest": commits[0],
        "oldest": commits[-1],
        "commits": len(commits),
        "feature_changes": len(found),
        "isolated": len(isolated),
        "isolated_share": share(len(isolated), len(found)),
        "median_files": median("files"),
        "median_production_files": median("production_files"),
        "median_outside_files": median("outside_files"),
        "confined": sum(change["outside_files"] == 0 for change in isolated),
        "confined_share": share(sum(change["outside_files"] == 0 for change in isolated), len(isolated)),
    }


def feature_isolation(pairs, domains, windows):
    """Files touched per isolated feature change: a commit changing production Rust of one feature.

    `outside_files` are its production Rust files in other domains (the coordinator, services,
    ...), and a confined change has none. Commits changing several features are counted, not
    measured: integrations and sweeps are not isolated changes.
    """
    paths = changed_paths(pairs)
    commits = [commit for commit, _ in pairs]
    changes = {commit: change for commit in commits
               if (change := feature_change(paths.get(commit, []), domains))}
    size = len(commits) // windows
    return {
        "overall": isolation_tally(commits, changes) if commits else None,
        "window_commits": size,
        "windows": [isolation_tally(commits[i * size:(i + 1) * size], changes)
                    for i in range(windows)] if size else [],
        "changes": changes,
    }


LONG_FUNCTIONS = (100, 200, 300)


def length_summary(lengths):
    lengths = sorted(lengths)
    return {
        "functions": len(lengths),
        "median": statistics.median(lengths) if lengths else 0,
        "p95": lengths[(len(lengths) - 1) * 95 // 100] if lengths else 0,
        "largest": max(lengths, default=0),
        **{f"over_{limit}": sum(n > limit for n in lengths) for limit in LONG_FUNCTIONS},
    }


def function_trend(revisions, crates):
    """Function lengths at each revision, production apart from test code."""
    surveyed = {}
    trend = []
    for revision in revisions:
        entries = rust_blobs(revision)
        for oid, data in read_blobs(o for o in entries.values() if o not in surveyed).items():
            source = data.decode("utf-8", "replace")
            code = mask(source)
            spans = rust_modules.test_spans(code, block_end)
            surveyed[oid] = source, code, [
                (decl["lines"], any(start <= decl["start"] < end for start, end in spans))
                for decl in declarations(code, "fn")]
        places = rust_modules.module_tree({p: surveyed[o][0] for p, o in entries.items()},
                                          {p: surveyed[o][1] for p, o in entries.items()}, crates, block_end)
        lengths = {False: [], True: []}
        for path, oid in entries.items():
            test_file = (places.get(path) or rust_modules.implied_place(path)).test
            for lines, in_test_item in surveyed[oid][2]:
                lengths[test_file or in_test_item].append(lines)
        trend.append({"revision": revision, "production": length_summary(lengths[False]),
                      "test": length_summary(lengths[True])})
    return trend


FITNESS_POLICY = "ci/arch-fitness/policy.json"


def fitness_policy(revision, path=None):
    """The gate's domain policy: `path`, else the one committed at `revision`, else None."""
    if path:
        return json.loads(Path(path).read_text())
    if not git("ls-tree", "--full-tree", revision, "--", FITNESS_POLICY).strip():
        return None
    return json.loads(git("cat-file", "blob", f"{revision}:{FITNESS_POLICY}"))


FITNESS_BASELINE = "ci/arch-fitness/baseline.json"


def fitness(revision, report_path=None):
    """The architecture fitness gate's cross-feature RepoTab mutation counts.

    The committed baseline (always read at `revision`) is the gate's ratcheted budget
    of (domain, field) pairs. A `gitcraft-arch-fitness report --json` for the same
    revision adds the measured pairs, their sites and mutating domains.
    """
    result = {}
    if git("ls-tree", "--full-tree", revision, "--", FITNESS_BASELINE).strip():
        baseline = json.loads(git("cat-file", "blob", f"{revision}:{FITNESS_BASELINE}"))
        result["baseline_cross_feature_mutations"] = len(baseline["repo_tab_mutations"])
    if report_path:
        measured = json.loads(Path(report_path).read_text())
        source = measured.get("source", {}).get("revision")
        if source != revision:
            raise ValueError(f"{report_path} measures {source}, not {revision}")
        mutations = measured["repo_tab"]["cross_mutations"]
        result["cross_feature_mutations"] = len(mutations)
        result["cross_feature_mutation_sites"] = sum(m["count"] for m in mutations)
        result["mutating_domains"] = len({m["domain"] for m in mutations})
        result["repo_tab_fields"] = measured["summary"]["repo_tab_fields"]
    return result


def policy_trends(revision, count, windows, policy, sources, codes):
    """The sections that need the gate's policy: isolated feature changes and function lengths."""
    pairs = first_parent_commits(revision, count)
    places = rust_modules.module_tree(sources, codes, policy["crates"], block_end)
    size = len(pairs) // windows
    # The end of each window, newest first, then the start of the oldest one.
    points = [pairs[i * size][0] for i in range(windows)] + [pairs[windows * size - 1][0]] if size else [revision]
    return {
        "feature_isolation": feature_isolation(pairs, rust_modules.Domains(policy, places), windows),
        "function_trend": function_trend(list(dict.fromkeys(points)), policy["crates"]),
    }


def report(revision, count, windows=3, fitness_report=None, policy_path=None):
    revision = git("rev-parse", "--verify", revision + "^{commit}").decode().strip()
    sources = sources_at(revision)
    codes = {}
    functions = []
    structs = []
    for path, source in sorted(sources.items()):
        code, found_functions, found_structs = source_metrics(path, source)
        codes[path] = code
        functions.extend(found_functions)
        structs.extend(found_structs)
    central = locate(codes)
    fields = named_fields(central["repo_tab_fields"][1]["body"])
    action_variants = re.findall(r"^    (\w+)(?:\s*[,({])", central["action"][1]["body"], re.M)
    # References identify collaborators for a manual writes/invariants audit; they aren't writes.
    references = {field: {} for field in fields}
    access = re.compile(r"\b(?:self|tab)\s*\.\s*(\w+)\b")
    for path, code in codes.items():
        counts = collections.Counter(access.findall(code))
        for field in fields:
            if counts[field]:
                references[field][path] = counts[field]
    lengths = sorted(f["lines"] for f in functions)
    policy = fitness_policy(revision, policy_path)
    return {
        "schema": 3,
        "revision": revision,
        "tree": git("rev-parse", revision + "^{tree}").decode().strip(),
        "method": "Lexical, all tracked Rust in src/ and crates/, including tests and cfg branches; see docs/architecture.md",
        "summary": {
            "rust_files": len(sources),
            "rust_lines": sum(len(s.splitlines()) for s in sources.values()),
            "functions": len(functions),
            "largest_function_lines": max(lengths, default=0),
            "function_lines_p95": lengths[(len(lengths) - 1) * 95 // 100] if lengths else 0,
            "repo_tab_fields": len(fields),
            "constructor_lines": central["constructor"][1]["lines"],
            "dispatcher_lines": central["dispatcher"][1]["lines"],
            "root_action_variants": len(action_variants),
        },
        "central_declarations": {kind: {"path": path, "line": decl["line"], "lines": decl["lines"]}
                                 for kind, (path, decl) in central.items()},
        "largest_functions": sorted(functions, key=lambda f: (-f["lines"], f["path"], f["line"]))[:25],
        "largest_structs": sorted(structs, key=lambda s: (-len(s["fields"]), s["path"], s["line"]))[:15],
        "repo_tab_field_references": references,
        "root_action_variants": action_variants,
        "history": history(revision, count),
        "change_amplification": amplification(revision, count, central, windows),
        "fitness": fitness(revision, fitness_report),
        **(policy_trends(revision, count, windows, policy, sources, codes) if policy else {}),
    }


def scalars(doc):
    """Comparable numbers of a full report or results file, any schema."""
    if "summary" not in doc:  # results files before schema 2 kept it as "after"
        return dict(doc["after"])
    values = dict(doc["summary"])
    overall = (doc.get("change_amplification") or {}).get("overall")
    if overall:
        values["amplification_commits"] = overall["commits"]
        for kind, n in overall["touches"].items():
            values[f"commits_touching_{kind}"] = n
            values[f"share_touching_{kind}"] = overall["shares"][kind]
    isolated = (doc.get("feature_isolation") or {}).get("overall")
    if isolated:
        for key in ("isolated", "isolated_share", "median_files", "median_production_files",
                    "median_outside_files", "confined_share"):
            values[f"isolation_{key}"] = isolated[key]
    if trend := doc.get("function_trend"):
        for scope in ("production", "test"):
            for key, value in trend[0][scope].items():
                values[f"{scope}_function_{key}"] = value
    for key, value in (doc.get("fitness") or {}).items():
        values[f"fitness_{key}"] = value
    return values


def deltas(before, after):
    old, new = scalars(before), scalars(after)
    metrics = {}
    for key in [*new, *(key for key in old if key not in new)]:
        a, b = old.get(key), new.get(key)
        metrics[key] = {"before": a, "after": b,
                        "delta": None if a is None or b is None else round(b - a, 4)}
    return {"revision": before.get("source_revision") or before.get("revision"), "metrics": metrics}


def results(result, compare=None):
    """The compact, checked-in summary (docs/architecture-results.json)."""
    amp = result["change_amplification"]
    # History keys are Git-quoted (core.quotePath); locations are plain paths.
    files = {diff_path(path, ""): churn for path, churn in result["history"]["files"].items()}
    held = sorted({path for paths in amp["locations"].values() for path in paths})
    doc = {
        "schema": 3,
        "source_revision": result["revision"],
        "source_tree": result["tree"],
        "method": result["method"],
        "summary": result["summary"],
        "central_declarations": result["central_declarations"],
        "history_window": {
            "first_parent_commits": len(result["history"]["commits_newest_first"]),
            "median_text_files_per_commit": result["history"]["median_text_files_per_commit"],
            "central_files": {path: files[path] for path in held if path in files},
        },
        "change_amplification": {key: amp[key] for key in
                                 ("locations", "overall", "window_commits", "windows")},
        "fitness": result["fitness"],
    }
    if "feature_isolation" in result:
        doc["feature_isolation"] = {key: value for key, value in result["feature_isolation"].items()
                                    if key != "changes"}
        doc["function_trend"] = result["function_trend"]
    if compare:
        doc["compare"] = compare
    return doc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", default="HEAD", help="immutable source/history endpoint")
    parser.add_argument("--commits", type=int, default=207, help="first-parent commits to survey")
    parser.add_argument("--windows", type=int, default=3,
                        help="equal consecutive trend windows within the surveyed commits")
    parser.add_argument("--fitness-report", type=Path,
                        help="`gitcraft-arch-fitness report --revision REV --json FILE` output for REV")
    parser.add_argument("--policy", type=Path,
                        help=f"domain policy to use instead of REV's {FITNESS_POLICY}, for revisions before it")
    parser.add_argument("--output", type=Path, help="write full JSON (otherwise stdout, unless --results)")
    parser.add_argument("--results", type=Path, help="write the compact results summary")
    parser.add_argument("--compare", type=Path,
                        help="print (and record in --results) deltas against a saved report or results file")
    args = parser.parse_args()
    if args.commits < 1:
        parser.error("--commits must be positive")
    if args.windows < 1:
        parser.error("--windows must be positive")
    # Read first: --compare and --results may name the same file.
    before = json.loads(args.compare.read_text()) if args.compare else None
    result = report(args.revision, args.commits, args.windows, args.fitness_report, args.policy)
    encoded = json.dumps(result, indent=2) + "\n"
    if args.output:
        args.output.write_text(encoded)
    elif not args.results:
        print(encoded, end="")
    compare = deltas(before, result) if before else None
    if args.results:
        args.results.write_text(json.dumps(results(result, compare), indent=2) + "\n")
    if compare:
        print(json.dumps(compare, indent=2))


if __name__ == "__main__":
    main()
