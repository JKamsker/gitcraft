"""Regression checks for the deliberately constrained maintainability workflow ABI.

This is not a general YAML parser. Unsupported mapping/needs layouts fail closed
so a workflow syntax change requires an explicit review of these policy checks.
"""

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
GATE = "rust-file-size"
SHARED = "./.github/workflows/rust-file-size.yml"
IDENTIFIER = r"[A-Za-z_][A-Za-z0-9_-]*"
COMPLEXITY_CHECK = "python3 ci/complexity_policy.py --revision HEAD"
SIZE_CHECK = "python3 ci/rust_file_size.py --revision HEAD"
# Pure operation-plan slices compiled with bare rustc (#193).
PLAN_CHECK = "python3 src/repo/operation_plan/check_plan.py"
GRAMMAR_CHECK = "python3 src/repo/operation_plan/check_grammar.py src/git/global_options.rs"
TOOLING_CHECK = "python3 -m unittest discover -s ci -p 'test_*.py' -v"
CLIPPY_CHECK = "python ci/clippy_packages.py"
# The app without its optional features. Linux only: none of them is specific to a platform.
MINIMAL_CHECK = "cargo clippy --locked --no-default-features --all-targets -- -D warnings"
AGGREGATE = "ci-result"
AGGREGATE_CHECK = "python3 ci/require_results.py --allow-skipped forges"
# A required check that is skipped counts as passing, so status jobs run after a failed,
# skipped or cancelled dependency. Only a cancelled pull request run skips them, so that the
# newer push's run does not wait for them, and only under a name that is not the required one:
# a plain `!cancelled()` would report the required check as skipped, which passes.
STATUS_CONDITION = ("${{ !cancelled() || github.event_name != 'pull_request' "
                    "|| !contains(needs.*.result, 'cancelled') }}")
STATUS_NAMES = {
    job: ("${{ (github.event_name != 'pull_request' || needs.rust-file-size.result && "
          f"!contains(needs.*.result, 'cancelled')) && '{check}' || '{check} (cancelled)' }}}}")
    for job, check in (("windows-test-result", "test (windows-latest)"), (AGGREGATE, "CI result"))}
BASELINE_CHECK = 'python3 ci/arch_baseline.py --event-range --revision HEAD'
ARCH_TESTS = "cargo test --locked --manifest-path ci/arch-fitness/Cargo.toml"
ARCH_CHECK = ('cargo run --locked --release --manifest-path ci/arch-fitness/Cargo.toml -- '
              'check --revision HEAD --markdown "$GITHUB_STEP_SUMMARY"')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def mapping(text, indent):
    """Read plain mapping entries and retain their nested bodies verbatim."""
    lines = text.splitlines()
    entries = []
    for number, line in enumerate(lines):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        depth = len(line) - len(line.lstrip(" "))
        if depth != indent:
            continue
        match = re.fullmatch(r" " * indent + rf"({IDENTIFIER}):(?:[ ]+(.*))?", line)
        require(match is not None, f"unsupported mapping entry: {line!r}")
        key, scalar = match.groups()
        require(key not in [entry[0] for entry in entries], f"duplicate mapping key: {key}")
        entries.append((key, scalar or "", number))
    return {
        key: (scalar, "\n".join(lines[start + 1:entries[index + 1][2] if index + 1 < len(entries) else len(lines)]))
        for index, (key, scalar, start) in enumerate(entries)
    }


def nested(entries, key, indent):
    require(key in entries, f"missing mapping: {key}")
    scalar, body = entries[key]
    require(not scalar, f"unsupported inline mapping: {key}")
    return mapping(body, indent)


def dependencies(fields):
    if "needs" not in fields:
        return set()
    scalar, body = fields["needs"]
    if scalar:
        require(not body.strip(), "mixed scalar and block needs")
        names = scalar[1:-1].split(",") if scalar.startswith("[") and scalar.endswith("]") else [scalar]
        names = [name.strip() for name in names if name.strip()]
    else:
        names = []
        for line in body.splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            match = re.fullmatch(rf"      - ({IDENTIFIER})", line)
            require(match is not None, "unsupported block needs")
            names.append(match.group(1))
    require(all(re.fullmatch(IDENTIFIER, name) for name in names), "unsupported needs expression")
    return set(names)


def job_steps(text, job):
    top = mapping(text, 0)
    jobs = nested(top, "jobs", 2)
    require(job in jobs, f"missing required job: {job}")
    fields = mapping(jobs[job][1], 4)
    require(not ({"if", "continue-on-error", "defaults", "container"} & fields.keys()),
            f"required job {job} can skip, soften, or retarget checks")
    require("defaults" not in top, "workflow defaults can retarget required checks")
    for owner, indent, allowed in ((top, 2, {"CARGO_TERM_COLOR"}),
                                    (fields, 6, {"VERSION", "PKG", "CARGO_PROFILE_DEV_DEBUG", "CARGO_INCREMENTAL"}
                                     if job == "windows-build" else {"VERSION", "PKG"})):
        if "env" in owner:
            variables = nested(owner, "env", indent)
            require(variables.keys() <= allowed, "ancestor environment can override required checks")
    if job == "windows-build":
        variables = nested(fields, "env", 6)
        require(variables == {"CARGO_PROFILE_DEV_DEBUG": ("line-tables-only", ""),
                              "CARGO_INCREMENTAL": ("'0'", "")},
                "Windows build must retain line tables and disable incremental compilation")
    require("steps" in fields and not fields["steps"][0], f"missing steps for {job}")
    blocks = re.split(r"(?m)^      - ", fields["steps"][1])
    require(not any(line.strip() and not line.lstrip().startswith("#")
                    for line in blocks[0].splitlines()), "unsupported steps layout")
    steps = [mapping("        " + block, 8) for block in blocks[1:]]
    checkouts = [step for step in steps if step.get("uses", ("",))[0] == "actions/checkout@v4"]
    require(bool(checkouts), f"required job {job} must check out the candidate")
    for step in checkouts:
        if "with" in step:
            options = nested(step, "with", 10)
            require(not ({"repository", "ref", "path"} & options.keys()),
                    "checkout can retarget required checks")
    return steps


def verify_required_commands(text, job, commands):
    steps = job_steps(text, job)
    for command in commands:
        matches = [step for step in steps if step.get("run", (None,))[0] == command]
        require(len(matches) == 1, f"required exact command missing or duplicated: {command}")
        step = matches[0]
        forbidden = {"if", "continue-on-error", "working-directory", "shell", "env"}
        if command == BASELINE_CHECK:
            forbidden.remove("env")
            env = nested(step, "env", 10)
            require(env == {"EVENT_NAME": ("${{ github.event_name }}", ""),
                            "BEFORE_SHA": ("${{ github.event.before }}", ""),
                            "REF_TYPE": ("${{ github.ref_type }}", "")}, "baseline range environment changed")
        require(not (forbidden & step.keys()),
                f"required command can skip, soften, or retarget checks: {command}")
        require(not step["run"][1].strip(), f"required command has trailing content: {command}")
        if command == CLIPPY_CHECK:
            setup = [candidate for candidate in steps
                     if candidate.get("uses", (None,))[0] == "actions/setup-python@v5"
                     and nested(candidate, "with", 10).get("python-version", (None,))[0] == "'3.12'"]
            require(len(setup) == 1 and steps.index(setup[0]) < steps.index(step),
                    "Python 3.12 setup must precede package lint")
            require(not ({"if", "continue-on-error", "env"} & setup[0].keys()),
                    "Python setup can skip, soften, or retarget package lint")


def verify_shared_gate(text):
    top = mapping(text, 0)
    require(set(nested(top, "on", 2)) == {"workflow_call"}, "shared gate must be reusable without filters")
    jobs = nested(top, "jobs", 2)
    require(bool(jobs), "shared gate has no jobs")
    # These fields can skip the check, soften failures, or inspect another tree.
    forbidden = r"(?:if|continue-on-error|working-directory|repository|ref|path|paths|paths-ignore)"
    require(not re.search(rf"^\s*(?:- )?{forbidden}:", text, re.M), "shared gate can skip, soften, or retarget checks")
    command = r"^\s+(?:- )?run: python3 ci/rust_file_size\.py --revision HEAD\s*$"
    require(re.search(command, text, re.M), "shared gate must check the complete immutable candidate")
    verify_required_commands(text, "check", (SIZE_CHECK, COMPLEXITY_CHECK, TOOLING_CHECK, ARCH_TESTS, ARCH_CHECK,
                                             BASELINE_CHECK, PLAN_CHECK, GRAMMAR_CHECK))
    steps = job_steps(text, "check")
    for command in (ARCH_TESTS, ARCH_CHECK):
        step = next(step for step in steps if step.get("run", (None,))[0] == command)
        limit = step.get("timeout-minutes", ("",))[0]
        require(limit.isdigit() and 0 < int(limit) <= 15, f"architecture step needs a short timeout: {command}")


def verify_callers(text):
    top = mapping(text, 0)
    require(not re.search(r"^\s+(?:paths|paths-ignore):", top["on"][1], re.M), "workflow path filters skip the gate")
    jobs = nested(top, "jobs", 2)
    require(GATE in jobs, "missing reusable size gate")
    fields = {}
    for name, (scalar, body) in jobs.items():
        require(not scalar, f"unsupported inline job: {name}")
        fields[name] = mapping(body, 4)
    gate = fields[GATE]
    require(gate.get("uses", (None,))[0] == SHARED, "size gate must call the shared workflow")
    require("if" not in gate and "continue-on-error" not in gate, "size gate must be unconditional and required")
    edges = {name: dependencies(job) for name, job in fields.items()}
    for name, job in fields.items():
        require("continue-on-error" not in job, f"job {name} softens required failures")
        condition = job.get("if", ("",))[0]
        if re.search(r"\b(?:always|failure|cancelled)\s*\(", condition):
            # Status-only jobs run after a failed/skipped/cancelled dependency
            # and fail on it, preserving the branch-protection result.
            body = "\n".join(line for line in jobs[name][1].splitlines() if not line.lstrip().startswith("#"))
            status_only = (name == "windows-test-result" and edges[name] == {GATE, "windows-tests"}
                           and not re.search(r"^\s+(?:- )?uses:", body, re.M)
                           and re.search(r'run: \|\n          test "\$TESTS_RESULT" = success\s*$', body))
            require(condition == STATUS_CONDITION and job.get("name", ("",))[0] == STATUS_NAMES.get(name)
                    and (status_only or (name == AGGREGATE and aggregate_step(body))),
                    f"job {name} bypasses dependency status")

    def reaches_gate(name, visiting):
        require(name in jobs, f"unknown dependency: {name}")
        require(name not in visiting, f"cyclic dependency: {name}")
        if name == GATE:
            return True
        parents = [reaches_gate(parent, visiting | {name}) for parent in edges[name]]
        return any(parents)

    for name in jobs:
        require(reaches_gate(name, set()), f"job {name} bypasses the size gate")
    if AGGREGATE in jobs:
        missing = set(jobs) - {AGGREGATE} - edges[AGGREGATE]
        require(not missing, f"jobs bypass the required {AGGREGATE}: {sorted(missing)}")


def aggregate_step(body):
    """The aggregate ends by deciding on every needed result, unsoftened."""
    fields = mapping(body, 4)
    require("steps" in fields and not fields["steps"][0], "aggregate has no steps")
    blocks = re.split(r"(?m)^      - ", fields["steps"][1])
    steps = [mapping("        " + block, 8) for block in blocks[1:]]
    require(bool(steps), "aggregate has no steps")
    last = steps[-1]
    if (last.get("run", (None,))[0] != AGGREGATE_CHECK or last["run"][1].strip()
            or set(last) - {"name", "run", "env"}):
        return False
    variables = nested(last, "env", 10) if "env" in last else {}
    return variables == {"NEEDS": ("${{ toJSON(needs) }}", "")}


class WorkflowGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        workflows = ROOT / ".github/workflows"
        cls.shared = (workflows / "rust-file-size.yml").read_text(encoding="utf-8")
        cls.callers = {name: (workflows / name).read_text(encoding="utf-8")
                       for name in ("ci.yml", "release.yml")}
        # Release lints nothing itself: it publishes only after CI (lint, windows-clippy)
        # passed for the same commit (ci/test_workflow_policy.py).
        cls.clippy = [(name, (workflows / name).read_text(encoding="utf-8"), job)
                      for name, job in (("ci.yml", "lint"), ("ci.yml", "windows-clippy"))]

    def test_shared_gate_checks_the_full_immutable_candidate(self):
        verify_shared_gate(self.shared)

    def test_every_ci_and_release_job_depends_on_the_gate(self):
        for name, text in self.callers.items():
            with self.subTest(workflow=name):
                verify_callers(text)

    def test_every_build_workflow_requires_strict_all_target_clippy(self):
        for name, text, job in self.clippy:
            with self.subTest(workflow=name):
                verify_required_commands(text, job, (CLIPPY_CHECK,))

    def test_the_build_without_default_features_is_a_strict_required_check(self):
        ci = self.callers["ci.yml"]
        verify_required_commands(ci, "lint", (MINIMAL_CHECK,))
        for old, new in ((f"run: {MINIMAL_CHECK}", f"run: {MINIMAL_CHECK} || true"),
                         (" --no-default-features", ""), (" --all-targets -- -D warnings", ""),
                         (f"run: {MINIMAL_CHECK}", f"continue-on-error: true\n        run: {MINIMAL_CHECK}")):
            changed = ci.replace(old, new)
            self.assertNotEqual(changed, ci, old)
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                verify_required_commands(changed, "lint", (MINIMAL_CHECK,))

    def test_package_lint_jobs_require_python_312_before_the_runner(self):
        for name, text, job in self.clippy:
            for old, new in (("actions/setup-python@v5", "actions/cache@v4"),
                             ("python-version: '3.12'", "python-version: '3.10'"),
                             ("uses: actions/setup-python@v5", "if: false\n        uses: actions/setup-python@v5")):
                with self.subTest(workflow=name, mutation=new), self.assertRaisesRegex(ValueError, "Python"):
                    verify_required_commands(text.replace(old, new), job, (CLIPPY_CHECK,))

    def required_commands(self):
        yield "shared-size", self.shared, "check", SIZE_CHECK
        yield "shared-policy", self.shared, "check", COMPLEXITY_CHECK
        yield "shared-tooling", self.shared, "check", TOOLING_CHECK
        yield "shared-architecture-tests", self.shared, "check", ARCH_TESTS
        yield "shared-architecture", self.shared, "check", ARCH_CHECK
        yield "shared-operation-plan", self.shared, "check", PLAN_CHECK
        yield "shared-operation-grammar", self.shared, "check", GRAMMAR_CHECK
        for name, text, job in self.clippy:
            yield name, text, job, CLIPPY_CHECK

    def test_required_complexity_commands_cannot_be_removed_or_weakened(self):
        weakened = {
            SIZE_CHECK: (SIZE_CHECK.replace("--revision HEAD", "--staged"),
                         SIZE_CHECK.replace("HEAD", "HEAD~1")),
            COMPLEXITY_CHECK: (COMPLEXITY_CHECK.replace("--revision HEAD", "--staged"),
                               COMPLEXITY_CHECK.replace("HEAD", "HEAD~1")),
            TOOLING_CHECK: (TOOLING_CHECK.replace("test_*.py", "test_complexity*.py"),
                            TOOLING_CHECK + " -k architecture"),
            ARCH_TESTS: (ARCH_TESTS + " -- --skip rules", ARCH_TESTS.replace("--locked ", "")),
            ARCH_CHECK: (ARCH_CHECK.replace(" check ", " report "),
                         ARCH_CHECK.replace(" check ", " ratchet "),
                         ARCH_CHECK.replace("--revision HEAD", "--revision HEAD~1"),
                         ARCH_CHECK.replace("--revision HEAD ", ""),
                         ARCH_CHECK.replace("check ", "check --baseline elsewhere.json ")),
            PLAN_CHECK: (PLAN_CHECK.replace("check_plan", "check_grammar"), "python3 -c pass"),
            GRAMMAR_CHECK: (GRAMMAR_CHECK.replace("src/git/global_options.rs", "/dev/null"),
                            GRAMMAR_CHECK.replace(" src/git/global_options.rs", "")),
            CLIPPY_CHECK: ("cargo clippy --locked --all-targets -- -D warnings",
                          CLIPPY_CHECK + " --root elsewhere",
                          CLIPPY_CHECK + " --package app"),
        }
        for name, text, job, command in self.required_commands():
            for replacement in ("", command + " || true", command + " && echo ignored", *weakened[command]):
                with self.subTest(workflow=name, replacement=replacement), self.assertRaisesRegex(ValueError, "exact command"):
                    verify_required_commands(text.replace(command, replacement), job, (command,))

    def test_shared_gate_requires_complete_tooling_discovery_without_filters_or_skips(self):
        selective = [TOOLING_CHECK.replace("test_*.py", path.name)
                     for path in sorted((ROOT / "ci").glob("test_*.py"))]
        mutations = ("", TOOLING_CHECK.replace("-s ci", "-s ci/fixtures"),
                     TOOLING_CHECK.replace("test_*.py", "test_complexity*.py"),
                     TOOLING_CHECK + " -k architecture", TOOLING_CHECK + " -f",
                     TOOLING_CHECK + " || true", TOOLING_CHECK + " && echo ignored", *selective)
        for replacement in mutations:
            with self.subTest(replacement=replacement), self.assertRaisesRegex(ValueError, "exact command"):
                verify_shared_gate(self.shared.replace(TOOLING_CHECK, replacement))

    def test_shared_gate_bounds_the_architecture_steps(self):
        verify_shared_gate(self.shared)
        for command in (ARCH_TESTS, ARCH_CHECK):
            for replacement in ("", "timeout-minutes: 360", "timeout-minutes: 0", "timeout-minutes: ${{ 360 }}"):
                changed = self.shared.replace(f"timeout-minutes: 10\n        run: {command}",
                                              f"{replacement}\n        run: {command}")
                with self.subTest(command=command, replacement=replacement), self.assertRaisesRegex(ValueError, "short timeout"):
                    self.assertNotEqual(changed, self.shared)
                    verify_shared_gate(changed)

    def test_shared_gate_rejects_duplicate_tooling_discovery(self):
        duplicated = self.shared + f"\n      - name: Duplicate tooling check\n        run: {TOOLING_CHECK}\n"
        with self.assertRaisesRegex(ValueError, "duplicated"):
            verify_shared_gate(duplicated)

    def test_required_complexity_steps_cannot_skip_soften_or_retarget_checks(self):
        for name, text, job, command in self.required_commands():
            for field in ("if: false", "continue-on-error: true", "working-directory: elsewhere",
                          "shell: echo {0}", "env:\n          RUSTFLAGS: --cap-lints allow"):
                changed = text.replace(f"        run: {command}", f"        {field}\n        run: {command}")
                with self.subTest(workflow=name, field=field), self.assertRaisesRegex(ValueError, "skip, soften, or retarget"):
                    verify_required_commands(changed, job, (command,))

    def test_required_jobs_and_checkouts_cannot_skip_soften_or_retarget_checks(self):
        for name, text, job, command in self.required_commands():
            for field in ("if: false", "continue-on-error: true", "defaults:\n      run:\n        working-directory: elsewhere",
                          "container:\n      image: rust:latest\n      env:\n        RUSTFLAGS: --cap-lints allow",
                          "container:\n      image: rust:latest\n      options: --env RUSTFLAGS=--cap-lints=allow"):
                changed = text.replace(f"  {job}:\n", f"  {job}:\n    {field}\n")
                with self.subTest(workflow=name, field=field), self.assertRaisesRegex(ValueError, "skip, soften, or retarget"):
                    verify_required_commands(changed, job, (command,))
            for field in ("repository: other/project", "ref: other-branch", "path: elsewhere"):
                changed = re.sub(
                    r"uses: actions/checkout@v4(\n        with:)?",
                    lambda m: f"uses: actions/checkout@v4\n        with:\n          {field}", text)
                with self.subTest(workflow=name, checkout=field), self.assertRaisesRegex(ValueError, "retarget"):
                    verify_required_commands(changed, job, (command,))

    def test_ancestor_environment_cannot_override_required_compiler_checks(self):
        overrides = ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS",
                     "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS", "CLIPPY_CONF_DIR",
                     "RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "PATH")
        for name, text, job, command in self.required_commands():
            for variable in overrides:
                for scope in ("workflow", "job"):
                    if scope == "workflow":
                        # Existing workflow envs are parsed by key, not substring matches
                        # against a nested job env or an unrelated step's environment.
                        if "env" in mapping(text, 0):
                            changed = text.replace("\nenv:\n", f"\nenv:\n  {variable}: --cap-lints allow\n", 1)
                        else:
                            changed = text + f"\nenv:\n  {variable}: --cap-lints allow\n"
                    else:
                        start = text.index(f"  {job}:\n")
                        prefix, body = text[:start], text[start:]
                        job_fields = mapping(nested(mapping(text, 0), "jobs", 2)[job][1], 4)
                        if "env" in job_fields:
                            body = body.replace("    env:\n", f"    env:\n      {variable}: --cap-lints allow\n", 1)
                        else:
                            body = body.replace(f"  {job}:\n", f"  {job}:\n    env:\n      {variable}: --cap-lints allow\n", 1)
                        changed = prefix + body
                    with self.subTest(workflow=name, scope=scope, variable=variable), self.assertRaisesRegex(ValueError, "ancestor environment"):
                        verify_required_commands(changed, job, (command,))

    def test_shared_gate_rejects_conditional_softened_or_retargeted_checks(self):
        for field in ("if: false", "continue-on-error: true", "working-directory: elsewhere",
                      "repository: other/project", "ref: other-branch", "path: elsewhere"):
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "skip, soften, or retarget"):
                verify_shared_gate(self.shared + "\n        " + field + "\n")

    def test_shared_gate_rejects_partial_or_ignored_checker_commands(self):
        for replacement in ("--staged", "--revision HEAD || true", "--revision HEAD~1", ""):
            with self.subTest(replacement=replacement), self.assertRaisesRegex(ValueError, "immutable candidate"):
                verify_shared_gate(self.shared.replace("--revision HEAD", replacement))

    def test_callers_reject_skipped_or_optional_gate_jobs(self):
        for field in ("if: false", "continue-on-error: true"):
            for name, text in self.callers.items():
                with self.subTest(workflow=name, field=field), self.assertRaisesRegex(ValueError, "unconditional"):
                    verify_callers(text.replace(f"  {GATE}:\n", f"  {GATE}:\n    {field}\n"))

    def test_callers_reject_path_filters_and_alternate_workflows(self):
        for name, text in self.callers.items():
            with self.subTest(workflow=name):
                with self.assertRaisesRegex(ValueError, "path filters"):
                    verify_callers(text.replace("  push:\n", "  push:\n    paths: ['src/**']\n"))
                with self.assertRaisesRegex(ValueError, "shared workflow"):
                    verify_callers(text.replace(SHARED, "./.github/workflows/optional.yml"))

    def test_new_jobs_and_removed_dependencies_cannot_bypass_the_gate(self):
        for name, text in self.callers.items():
            with self.subTest(workflow=name):
                with self.assertRaisesRegex(ValueError, "bypasses"):
                    verify_callers(text + "\n  ungated:\n    runs-on: ubuntu-latest\n")
                with self.assertRaisesRegex(ValueError, "bypasses"):
                    verify_callers(text.replace("    needs: rust-file-size\n", ""))

    def test_dependency_status_and_failure_softening_cannot_bypass_the_gate(self):
        for name, text in self.callers.items():
            with self.subTest(workflow=name):
                for field in ("if: always()", "continue-on-error: true"):
                    with self.subTest(field=field), self.assertRaisesRegex(ValueError, "bypasses dependency status|softens"):
                        verify_callers(text.replace("    needs: rust-file-size\n", f"    needs: rust-file-size\n    {field}\n", 1))
        ci = self.callers["ci.yml"]
        for old, new in (('test "$TESTS_RESULT" = success', 'echo ignored'),
                         ("if: " + STATUS_CONDITION, "if: ${{ !cancelled() }}"),
                         (" || github.event_name != 'pull_request' ||", " ||"),
                         ("name: " + STATUS_NAMES[AGGREGATE], "name: CI result"),
                         ("name: " + STATUS_NAMES["windows-test-result"], "name: test (windows-latest)"),
                         (AGGREGATE_CHECK, AGGREGATE_CHECK + " || true"),
                         (AGGREGATE_CHECK, AGGREGATE_CHECK + " --allow-skipped test"),
                         (AGGREGATE_CHECK, AGGREGATE_CHECK + "\n          || true"),
                         ("NEEDS: ${{ toJSON(needs) }}\n        run: " + AGGREGATE_CHECK,
                          "NEEDS: '{}'\n        run: " + AGGREGATE_CHECK),
                         ("run: " + AGGREGATE_CHECK, "continue-on-error: true\n        run: " + AGGREGATE_CHECK)):
            changed = ci.replace(old, new)
            self.assertNotEqual(changed, ci, old)
            with self.subTest(old=old, new=new), self.assertRaisesRegex(ValueError, "bypasses dependency status"):
                verify_callers(changed)

    def test_every_ci_job_is_required_by_the_aggregate(self):
        ci = self.callers["ci.yml"]
        for job in ("lint", "test", "recovery-recording", "windows-clippy", "windows-tests", "package-smoke", "forges"):
            before, aggregate = ci.split(f"\n  {AGGREGATE}:\n")
            aggregate = re.sub(rf"(    needs: \[[^\]]*?)\b{job}, ", r"\1", aggregate, count=1)
            aggregate = re.sub(rf"(    needs: \[[^\]]*?), {job}\]", r"\1]", aggregate, count=1)
            changed = f"{before}\n  {AGGREGATE}:\n{aggregate}"
            self.assertNotEqual(changed, ci, job)
            with self.subTest(job=job), self.assertRaisesRegex(ValueError, "bypass the required"):
                verify_callers(changed)

    def test_unknown_and_cyclic_dependencies_fail_even_with_a_gate_dependency(self):
        for dependency in ("missing", "ungated"):
            text = self.callers["ci.yml"] + f"\n  ungated:\n    needs: [rust-file-size, {dependency}]\n"
            with self.subTest(dependency=dependency), self.assertRaisesRegex(ValueError, "unknown|cyclic"):
                verify_callers(text)

    def test_mapping_and_dependency_syntax_fail_closed(self):
        for text in ("jobs: {}", "jobs: &shared", "jobs:\njobs:"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                nested(mapping(text, 0), "jobs", 2)
        for scalar in ("${{ needs.dynamic }}", "[gate, ${{ needs.dynamic }}]"):
            with self.subTest(scalar=scalar), self.assertRaisesRegex(ValueError, "unsupported needs"):
                dependencies({"needs": (scalar, "")})


if __name__ == "__main__":
    unittest.main()
