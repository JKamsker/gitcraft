"""The pre-push command runs exactly CI's gate commands (issue #211)."""

import json
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).parent))
import check  # noqa: E402
from test_workflow_gates import (ARCH_CHECK, BASELINE_CHECK, CLIPPY_CHECK, COMPLEXITY_CHECK,  # noqa: E402
                                 GRAMMAR_CHECK, MINIMAL_CHECK, PLAN_CHECK, SIZE_CHECK, TOOLING_CHECK)

# CI's boundary check without its `--markdown "$GITHUB_STEP_SUMMARY"` output.
ARCH_LOCAL = ARCH_CHECK.split(" --markdown ")[0]
# CI's baseline-growth check against a local target instead of the GitHub event's range.
BASELINE_LOCAL = BASELINE_CHECK.replace("--event-range", "--base origin/dev")

WORKFLOWS = Path(__file__).resolve().parents[1] / ".github/workflows"


def normalized(command):
    words = shlex.split(command) if isinstance(command, str) else list(command)
    return [("python" if word in ("python", "python3") else word) for word in words if word != "-v"]


class PrePushTests(unittest.TestCase):
    def test_the_gates_are_the_commands_ci_requires(self):
        ci = [normalized(command) for command in
              ("cargo fmt --check", TOOLING_CHECK, BASELINE_LOCAL, SIZE_CHECK, COMPLEXITY_CHECK, PLAN_CHECK,
               GRAMMAR_CHECK, ARCH_LOCAL, CLIPPY_CHECK, MINIMAL_CHECK)]
        self.assertEqual([normalized(command) for _, command in check.gates("origin/dev")], ci)
        self.assertEqual(check.plan()[:len(ci)], check.gates("origin/dev"))
        workflows = "".join(path.read_text(encoding="utf-8") for path in WORKFLOWS.glob("*.yml"))
        for command in ("cargo fmt --check", TOOLING_CHECK, SIZE_CHECK, COMPLEXITY_CHECK, PLAN_CHECK, GRAMMAR_CHECK,
                        ARCH_CHECK, CLIPPY_CHECK, MINIMAL_CHECK, BASELINE_CHECK):
            self.assertIn(f"run: {command}\n", workflows)
        self.assertNotEqual(ARCH_LOCAL, ARCH_CHECK)
        self.assertNotEqual(BASELINE_LOCAL, BASELINE_CHECK)

    def test_the_baseline_gate_compares_with_the_given_or_the_fork_s_dev_branch(self):
        self.assertIn((check.BASELINE_GATE, [check.PYTHON, "ci/arch_baseline.py", "--base", "fork/dev",
                                             "--revision", "HEAD"]), check.plan(base="fork/dev"))
        with tempfile.TemporaryDirectory() as folder:
            def git(*args):
                subprocess.run(["git", *args], cwd=folder, check=True, capture_output=True)

            git("init", "-q")
            self.assertEqual(check.default_base(folder), "origin/dev")
            git("remote", "add", "origin", "https://github.com/Vancete/gitcraft")
            self.assertEqual(check.default_base(folder), "origin/dev")
            git("remote", "add", "fork", "git@github.com:JKamsker/gitcraft.git")
            self.assertEqual(check.default_base(folder), "fork/dev")
            git("remote", "add", "jk", "https://github.com/JKamsker/gitcraft-other")
            self.assertEqual(check.default_base(folder), "fork/dev")

    def test_the_local_baseline_command_rejects_undeclared_growth_on_the_branch(self):
        _, command = next(step for step in check.plan(base="fork/dev") if step[0] == check.BASELINE_GATE)
        script = Path(__file__).with_name("arch_baseline.py")
        command = [sys.executable, str(script), *command[2:]]
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args):
                return subprocess.run(["git", *args], cwd=root, check=True, capture_output=True, text=True).stdout

            git("init", "-q")
            git("config", "user.name", "Fixture")
            git("config", "user.email", "fixture@example.invalid")
            baseline = root / "ci/arch-fitness/baseline.json"
            baseline.parent.mkdir(parents=True)
            old = {"budgets": {"a": {"domains": 1}}, "forbidden_edges": [], "cycles": [],
                   "repo_tab_mutations": [], "reexports": []}
            baseline.write_text(json.dumps(old))
            git("add", ".")
            git("commit", "-qm", "dev")
            git("update-ref", "refs/remotes/fork/dev", "HEAD")
            (root / "unrelated").write_text("change")
            git("add", ".")
            git("commit", "-qm", "branch without growth")
            self.assertEqual(subprocess.run(command, cwd=root, capture_output=True).returncode, 0)
            baseline.write_text(json.dumps({**old, "budgets": {"a": {"domains": 2}}}))
            git("add", ".")
            git("commit", "-qm", "undeclared growth")
            result = subprocess.run(command, cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn("budget/a/domains=2", result.stderr)

    def test_focused_full_and_default_plans(self):
        self.assertEqual(check.plan()[-1][1], ["cargo", "test", "--locked", "--no-run"])
        focused = check.plan(["repo::stack", "git::drafts"])
        self.assertEqual([command for _, command in focused[-2:]],
                         [["cargo", "test", "--locked", "repo::stack"], ["cargo", "test", "--locked", "git::drafts"]])
        self.assertEqual(check.plan(full=True)[-1][1], ["cargo", "test", "--locked"])

    def test_the_recovery_harness_is_opt_in_and_runs_like_ci(self):
        self.assertNotIn(check.RECOVERY, check.plan())
        self.assertNotIn(check.RECOVERY, check.plan(full=True))
        self.assertEqual(check.plan(["x"], recovery=True)[-1], check.RECOVERY)
        name, command = check.RECOVERY
        self.assertEqual(check.environment(name), {"RUSTFLAGS": "--cfg recovery_recording"})
        self.assertEqual(check.environment(check.GATES[0][0]), {})
        ci = (WORKFLOWS / "ci.yml").read_text(encoding="utf-8")
        self.assertIn(f"\n          {shlex.join(command)}\n", ci)
        self.assertIn("RUSTFLAGS: --cfg recovery_recording\n", ci)
        lowered, extra = check.low_priority(command)
        self.assertTrue(lowered[:3] == ["nice", "-n", "19"] or extra.get("creationflags") == 0x40)

    def test_cargo_runs_at_low_priority(self):
        command, extra = check.low_priority(["cargo", "test"])
        self.assertTrue(command[:3] == ["nice", "-n", "19"] or extra.get("creationflags") == 0x40)
        self.assertEqual(check.low_priority(["python3", "x.py"]), (["python3", "x.py"], {}))
        command, extra = check.low_priority(["python3", "ci/clippy_packages.py"])
        self.assertTrue(command[:3] == ["nice", "-n", "19"] or extra.get("creationflags") == 0x40)
        for checker in (check.PLAN_CHECKER, check.GRAMMAR_CHECKER):
            command, extra = check.low_priority(["python3", checker])
            self.assertTrue(command[:3] == ["nice", "-n", "19"] or extra.get("creationflags") == 0x40)

    def test_dry_run_prints_without_running(self):
        self.assertEqual(check.main(["--dry-run", "--test", "x"]), 0)


if __name__ == "__main__":
    unittest.main()
