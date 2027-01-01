#!/usr/bin/env python3
"""The pre-push check: CI's fast gates, run locally before a push or a pull request (issue #211).

    python3 ci/check.py                         # gates + compile every test target
    python3 ci/check.py --test repo::stack      # gates + those tests (repeatable)
    python3 ci/check.py --full                  # gates + the whole Linux/macOS test suite
    python3 ci/check.py --recovery              # also the parking recovery harness (slow)
    python3 ci/check.py --base fork/dev         # compare the architecture baseline with another target
    python3 ci/check.py --dry-run               # print the commands only

The gates are the exact commands CI runs: formatting, the tooling tests, the
architecture baseline-growth check (against the merge base with `dev` instead of
CI's event range), the Rust file-size and complexity-policy checks of the committed
tree (`--revision HEAD`, so commit first), the pure operation-plan compiles, the architecture boundary check
of the committed tree, and strict all-target Clippy for every package and for the app without
its default features. Cargo and rustc run at the lowest OS priority. Windows shards:
after `python ci/windows-test-build.py`,
`python ci/test-shards.py --check-only` and `python ci/test-shards.py <shard>`
run the CI shards natively. It stops at the first failure.
"""

import argparse
import os
import re
import shlex
import subprocess
import sys

WINDOWS = sys.platform == "win32"
PYTHON = "python" if WINDOWS else "python3"

# Pure operation-plan slices that check_plan.py/check_grammar.py compile with bare rustc (#193).
PLAN_CHECKER = "src/repo/operation_plan/check_plan.py"
GRAMMAR_CHECKER = "src/repo/operation_plan/check_grammar.py"
COMPILES = ("ci/clippy_packages.py", PLAN_CHECKER, GRAMMAR_CHECKER)

# The same commands as .github/workflows (ci/test_workflow_gates.py pins them). gates() adds
# the baseline-growth check, whose comparison target is local.
GATES = (
    ("formatting", ["cargo", "fmt", "--check"]),
    ("tooling tests", [PYTHON, "-m", "unittest", "discover", "-s", "ci", "-p", "test_*.py"]),
    ("Rust file size", [PYTHON, "ci/rust_file_size.py", "--revision", "HEAD"]),
    ("complexity policy", [PYTHON, "ci/complexity_policy.py", "--revision", "HEAD"]),
    ("operation plan", [PYTHON, PLAN_CHECKER]),
    ("operation grammar", [PYTHON, GRAMMAR_CHECKER, "src/git/global_options.rs"]),
    # CI's boundary check, without its step-summary output.
    ("architecture boundaries", ["cargo", "run", "--locked", "--release", "--manifest-path",
                                 "ci/arch-fitness/Cargo.toml", "--", "check", "--revision", "HEAD"]),
    ("clippy and complexity gate", [PYTHON, "ci/clippy_packages.py"]),
    ("clippy without default features", ["cargo", "clippy", "--locked", "--no-default-features", "--all-targets",
                                        "--", "-D", "warnings"]),
)


# CI's `arch_baseline.py --event-range` compares a pull request with its target. Locally there is
# no GitHub event, so the committed HEAD is compared with its merge base with the target branch.
BASELINE_GATE = "architecture baseline growth"
# The fork that takes pull requests; a checkout may call it `origin` or `fork` (AGENTS.md).
FORK = re.compile(r"[/:]JKamsker/gitcraft(?:\.git)?/?$", re.IGNORECASE)


def default_base(cwd=None):
    """`<remote>/dev` of the remote that points at the fork, else `origin/dev`."""
    remotes = subprocess.run(["git", "remote", "-v"], cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                             text=True).stdout
    for line in remotes.splitlines():
        fields = line.split()
        if len(fields) >= 2 and FORK.search(fields[1]):
            return f"{fields[0]}/dev"
    return "origin/dev"


def gates(base):
    steps = list(GATES)
    steps.insert(2, (BASELINE_GATE, [PYTHON, "ci/arch_baseline.py", "--base", base, "--revision", "HEAD"]))
    return steps


# The parking recovery harness (#205): its own Cargo package, built with a cfg of its own and
# run by CI's `recovery-recording` job on Linux and Windows. A few minutes, so opt-in here.
RECOVERY_MANIFEST = "src/resolver/park/checks/Cargo.toml"
RECOVERY = ("recovery recording harness",
            ["cargo", "test", "--locked", "--manifest-path", RECOVERY_MANIFEST, "--", "--nocapture"])
RECOVERY_ENV = {"RUSTFLAGS": "--cfg recovery_recording"}


def plan(tests=(), full=False, recovery=False, base="origin/dev"):
    steps = gates(base)
    if full:
        steps.append(("all tests", ["cargo", "test", "--locked"]))
    elif tests:
        steps += [(f"tests: {name}", ["cargo", "test", "--locked", name]) for name in tests]
    else:
        steps.append(("compile every test target", ["cargo", "test", "--locked", "--no-run"]))
    if recovery:
        steps.append(RECOVERY)
    return steps


def environment(name):
    """Extra variables for a step: only the recovery harness needs any."""
    return RECOVERY_ENV if name == RECOVERY[0] else {}


def low_priority(command):
    """Cargo, rustc (also via the Clippy gate and plan checkers) and their children yield (AGENTS.md)."""
    if command[0] != "cargo" and (command[1:2] or [""])[0] not in COMPILES:
        return command, {}
    if WINDOWS:
        return command, {"creationflags": 0x40}  # IDLE_PRIORITY_CLASS, inherited by rustc
    return ["nice", "-n", "19", *command], {}


def dirty():
    status = subprocess.run(["git", "status", "--porcelain", "--untracked-files=no"],
                            stdout=subprocess.PIPE, text=True)
    return bool(status.stdout.strip())


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="append", default=[], help="a libtest filter to run (repeatable)")
    parser.add_argument("--full", action="store_true", help="run the whole test suite")
    parser.add_argument("--recovery", action="store_true",
                        help="also run the parking recovery harness, as CI's recovery-recording job does")
    parser.add_argument("--base", help="target branch of the architecture baseline comparison "
                                       "(default: dev of the remote pointing at JKamsker/gitcraft, else origin/dev)")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    steps = plan(args.test, args.full, args.recovery, args.base or default_base())
    if args.dry_run:
        for name, command in steps:
            prefix = "".join(f"{key}={shlex.quote(value)} " for key, value in environment(name).items())
            print(f"{name}: {prefix}{shlex.join(command)}")
        return 0
    if dirty():
        print("note: uncommitted changes; the size and policy gates check the committed HEAD, as CI does.")
    for name, command in steps:
        command, extra = low_priority(command)
        if environment(name):
            extra["env"] = {**os.environ, **environment(name)}
        print(f"==> {name}: {shlex.join(command)}", flush=True)
        status = subprocess.run(command, **extra).returncode
        if status:
            print(f"FAILED: {name} (exit {status}). Fix it before pushing; CI runs the same command.")
            return status
    print("All pre-push checks passed.")
    return 0


if __name__ == "__main__":
    os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    sys.exit(main())
