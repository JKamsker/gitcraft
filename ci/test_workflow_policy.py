"""Workflow triggers, conditional jobs, concurrency and release gating (issue #211).

Uses the constrained reader of ci/test_workflow_gates.py; unsupported layouts fail
closed. Concurrency and `if:` expressions are evaluated for concrete events by a
small evaluator of the expression subset these workflows use.
"""

import itertools
from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).parent))
import await_ci  # noqa: E402
import check  # noqa: E402
import stress  # noqa: E402
from test_workflow_gates import dependencies, mapping, nested  # noqa: E402

WORKFLOWS = Path(__file__).resolve().parents[1] / ".github/workflows"
EVENTS = ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch")
SHA_A, SHA_B = "a" * 40, "b" * 40


def read(name):
    return (WORKFLOWS / name).read_text(encoding="utf-8")


def jobs_of(text):
    return {name: mapping(body, 4) for name, (_, body) in nested(mapping(text, 0), "jobs", 2).items()}


def scalar(fields, key):
    return fields.get(key, ("",))[0]


def evaluate(expression, github, needs=None, cancelled=False):
    """Evaluate `${{ … }}` templates (or a bare `if:` expression) for one event."""
    def value(source):
        source = source.strip()
        python = re.sub(r"\bformat\(", "_format(", source)
        python = python.replace("&&", " and ").replace("||", " or ")
        python = re.sub(r"!(?!=)", " not ", python)
        python = re.sub(r"\bgithub\.([A-Za-z_.]+)", lambda m: f"_github({m.group(1)!r})", python)
        python = re.sub(r"\bneeds\.([A-Za-z_-]+)\.outputs\.([A-Za-z_-]+)",
                        lambda m: f"_needs({m.group(1)!r}, {m.group(2)!r})", python)
        python = re.sub(r"\bneeds\.([A-Za-z_-]+)\.result\b", lambda m: f"_needs({m.group(1)!r}, 'result')", python)
        python = python.replace("needs.*.result", "_results")
        python = re.sub(r"\bstartsWith\(", "_starts(", python)
        require = {"_format": lambda text, *args: text.format(*args),
                   "_github": lambda path: github.get(path, ""),
                   "_needs": lambda job, key: (needs or {}).get(job, {}).get(key, ""),
                   "_starts": lambda text, prefix: str(text).startswith(prefix),
                   "_results": [job.get("result") for job in (needs or {}).values()],
                   "contains": lambda items, item: item in items, "cancelled": lambda: cancelled,
                   "true": True, "false": False}
        return eval(python, {"__builtins__": {}}, require)  # noqa: S307 - fixed workflow text only

    if "${{" not in expression:
        return value(expression)
    parts = re.split(r"\$\{\{(.*?)\}\}", expression)
    if len(parts) == 3 and not parts[0] and not parts[2]:
        return value(parts[1])
    return "".join(part if index % 2 == 0 else str(value(part)) for index, part in enumerate(parts))


def event(name, ref, sha=SHA_A, **extra):
    return {"event_name": name, "ref": ref, "sha": sha, **extra}


class TriggerTests(unittest.TestCase):
    def test_ci_runs_for_prs_merge_queue_dev_pushes_tags_nightly_and_by_hand(self):
        triggers = nested(mapping(read("ci.yml"), 0), "on", 2)
        self.assertEqual(set(triggers), {"push", "pull_request", "merge_group", "schedule", "workflow_dispatch"})
        push = nested(triggers, "push", 4)
        self.assertIn("dev", scalar(push, "branches"))
        self.assertIn('"v*"', scalar(push, "tags"))
        self.assertEqual(scalar(nested(triggers, "merge_group", 4), "types"), "[checks_requested]")

    def test_shared_workflows_are_reusable_only(self):
        for name in ("package.yml", "windows-tests.yml", "rust-file-size.yml"):
            with self.subTest(workflow=name):
                self.assertEqual(set(nested(mapping(read(name), 0), "on", 2)), {"workflow_call"})


class ConcurrencyTests(unittest.TestCase):
    def setUp(self):
        concurrency = nested(mapping(read("ci.yml"), 0), "concurrency", 2)
        self.group, self.cancel = scalar(concurrency, "group"), scalar(concurrency, "cancel-in-progress")

    def outcome(self, github):
        return evaluate(self.group, github), evaluate(self.cancel, github)

    def test_a_newer_pr_push_cancels_only_the_same_pr(self):
        first, cancel = self.outcome(event("pull_request", "refs/pull/7/merge", SHA_A))
        second, _ = self.outcome(event("pull_request", "refs/pull/7/merge", SHA_B))
        other, _ = self.outcome(event("pull_request", "refs/pull/8/merge", SHA_A))
        self.assertTrue(cancel)
        self.assertEqual(first, second)
        self.assertNotEqual(first, other)

    def test_merge_queue_candidates_pushes_and_nightlies_never_cancel_each_other(self):
        cases = [event("merge_group", "refs/heads/gh-readonly-queue/dev/pr-7-" + SHA_A, SHA_A),
                 event("merge_group", "refs/heads/gh-readonly-queue/dev/pr-8-" + SHA_B, SHA_B),
                 event("push", "refs/heads/dev", SHA_A), event("push", "refs/heads/dev", SHA_B),
                 event("push", "refs/tags/v1.0.0", SHA_A), event("schedule", "refs/heads/dev", SHA_A),
                 event("workflow_dispatch", "refs/heads/dev", SHA_A)]
        groups = []
        for github in cases:
            group, cancel = self.outcome(github)
            with self.subTest(github=github):
                self.assertFalse(cancel)
            groups.append(group)
        self.assertEqual(len(set(groups)), len(groups), groups)

    def test_the_old_ref_only_group_is_rejected_for_merge_queues(self):
        old = "ci-${{ github.ref }}"
        first = evaluate(old, event("push", "refs/heads/dev", SHA_A))
        second = evaluate(old, event("push", "refs/heads/dev", SHA_B))
        self.assertEqual(first, second)  # the pattern the issue reported as cancelling post-merge runs
        self.assertNotEqual(self.group, old)


class CiJobTests(unittest.TestCase):
    def setUp(self):
        self.jobs = jobs_of(read("ci.yml"))

    def test_linux_tests_cover_the_release_runner_and_the_latest_ubuntu(self):
        test = self.jobs["test"]
        self.assertEqual(scalar(test, "name"), "test (${{ matrix.os }})")
        matrix = nested(nested(test, "strategy", 6), "matrix", 8)
        self.assertEqual(scalar(matrix, "os"), "[ubuntu-22.04, ubuntu-latest]")
        self.assertNotIn("matrix.os ==", test["steps"][1])
        # One `cargo test` runs the whole suite: no test is skipped or moved to its own step
        # (the palette and bisect timeout isolations' causes are fixed, #211).
        self.assertIn("cargo test --locked -- --nocapture\n", test["steps"][1])
        self.assertNotIn("--skip", test["steps"][1])
        package = jobs_of(read("package.yml"))["build"]
        self.assertIn("os: ubuntu-22.04", package["strategy"][1])

    def test_the_stable_windows_and_aggregate_check_names_are_kept(self):
        for job, check_name in self.STATUS_JOBS.items():
            green = dict.fromkeys(dependencies(self.jobs[job]), {"result": "success"})
            for name in EVENTS:
                with self.subTest(job=job, event=name):
                    self.assertEqual(self.status(job, name, green), (True, check_name))

    STATUS_JOBS = {"windows-test-result": "test (windows-latest)", "ci-result": await_ci.REQUIRED_JOB}

    def status(self, job, event_name, needs, cancelled=False):
        """Whether the status job runs, and the name of its check."""
        github = event(event_name, "refs/heads/dev")
        return (bool(evaluate(scalar(self.jobs[job], "if"), github, needs, cancelled)),
                evaluate(scalar(self.jobs[job], "name"), github, needs))

    def test_a_skipped_status_job_never_has_the_required_name(self):
        for job, check_name in self.STATUS_JOBS.items():
            names = sorted(dependencies(self.jobs[job]))
            # The gate and one other job stand for all: the expressions only ask whether any was cancelled.
            for gate, other in itertools.product(("success", "failure", "cancelled", "skipped"), repeat=2):
                needs = {name: {"result": gate if name == "rust-file-size" else other} for name in names}
                for name, cancelled in itertools.product(EVENTS, (False, True)):
                    runs, shown = self.status(job, name, needs, cancelled)
                    with self.subTest(job=job, event=name, gate=gate, other=other, cancelled=cancelled):
                        superseded = name == "pull_request" and cancelled and "cancelled" in (gate, other)
                        self.assertEqual(runs, not superseded)
                        if not runs:
                            self.assertNotEqual(shown, check_name)
                        elif "cancelled" not in (gate, other):
                            self.assertEqual(shown, check_name)
            # Were GitHub to name a skipped job without its needs, the name must not be the required one either.
            self.assertNotEqual(self.status(job, "pull_request", {}, True)[1], check_name)

    def test_only_pull_requests_can_miss_the_required_check(self):
        for job, check_name in self.STATUS_JOBS.items():
            needs = dict.fromkeys(dependencies(self.jobs[job]), {"result": "cancelled"})
            for name in set(EVENTS) - {"pull_request"}:
                with self.subTest(job=job, event=name):
                    self.assertEqual(self.status(job, name, needs, True), (True, check_name))

    def test_windows_clippy_is_native_required_and_parallel_with_the_build(self):
        clippy = self.jobs["windows-clippy"]
        self.assertEqual(scalar(clippy, "runs-on"), "windows-latest")
        self.assertEqual(dependencies(clippy), {"rust-file-size"})
        self.assertEqual(dependencies(self.jobs["windows-tests"]), {"rust-file-size"})
        self.assertIn("windows-clippy", dependencies(self.jobs["ci-result"]))
        self.assertNotIn("if", clippy)
        self.assertNotIn("continue-on-error", clippy)
        self.assertNotIn("ci/clippy_packages.py", read("windows-tests.yml"))

    def test_the_recovery_harness_runs_natively_on_linux_and_windows_and_is_required(self):
        job = self.jobs["recovery-recording"]
        matrix = nested(nested(job, "strategy", 6), "matrix", 8)
        self.assertEqual(scalar(matrix, "os"), "[ubuntu-latest, windows-latest]")
        self.assertEqual(scalar(job, "runs-on"), "${{ matrix.os }}")
        self.assertEqual(dependencies(job), {"rust-file-size"})
        self.assertIn("recovery-recording", dependencies(self.jobs["ci-result"]))
        self.assertNotIn("if", job)
        self.assertNotIn("continue-on-error", job)
        # The cfg selects the recording Git boundaries; the harness builds nothing else.
        self.assertEqual(nested(job, "env", 6), {"RUSTFLAGS": ("--cfg recovery_recording", "")})
        steps = job["steps"][1]
        command = " ".join(check.RECOVERY[1])
        self.assertIn(f"run: cargo test --locked --manifest-path {check.RECOVERY_MANIFEST} --no-run\n", steps)
        run = steps[steps.index("python ci/libtest_watchdog.py --name recovery-recording"):]
        self.assertIn(f"--deadline 1080 --stall 600 --\n          {command}\n", run)
        self.assertNotIn("--skip", steps)
        self.assertIn("timeout-minutes: 20", steps)  # above the watchdog's 18-minute deadline
        # Fixtures on the runner's local temp disk: on Windows %TEMP% is on the slow OS disk.
        harness = steps[steps.index("- name: Recovery recording harness"):steps.index(run)]
        self.assertIn("TEMP: ${{ runner.temp }}\n", harness)
        self.assertIn("TMP: ${{ runner.temp }}\n", harness)
        self.assertIn("run: python ci/windows_volumes.py\n", steps)
        # Its own target directory and cache: the cfg never thrashes the main crate's.
        self.assertIn("workspaces: src/resolver/park/checks -> target", steps)
        self.assertIn("shared-key: recovery-recording-v1", steps)
        upload = steps[steps.index("- name: Upload test reports"):]
        self.assertIn("if: always()", upload)
        self.assertIn("path: ci-reports/", upload)
        self.assertIn("test-report-recovery-recording-${{ matrix.os }}-attempt-${{ github.run_attempt }}", upload)

    def test_parked_merges_lose_power_in_the_required_linux_jobs(self):
        steps = self.jobs["test"]["steps"][1]
        self.assertIn("        run: python3 ci/power_cut.py\n", steps)
        self.assertNotIn("continue-on-error", steps)
        self.assertIn("test", dependencies(self.jobs["ci-result"]))

    def test_pull_requests_run_the_release_packaging_with_a_prerelease_version(self):
        smoke, version = self.jobs["package-smoke"], self.jobs["package-version"]
        self.assertEqual(scalar(smoke, "uses"), "./.github/workflows/package.yml")
        self.assertNotIn("if", smoke)
        self.assertNotIn("if", version)
        self.assertIn("ci/release_version.py compute --dev true", version["steps"][1])
        release = jobs_of(read("release.yml"))
        self.assertEqual(scalar(release["build"], "uses"), "./.github/workflows/package.yml")
        package = read("package.yml")
        self.assertIn('python ci/release_version.py apply "$VERSION"', package)
        self.assertIn('rpm_version="$(python ci/release_version.py rpm "$VERSION")"', package)
        self.assertNotIn("tr '-' '~'", package)

    def test_the_forge_lane_runs_for_forge_changes_nightly_and_by_hand_only(self):
        condition = scalar(self.jobs["forges"], "if")
        self.assertEqual(dependencies(self.jobs["forges"]), {"rust-file-size", "changes"})
        for github, forge, expected in ((event("pull_request", "r"), "true", True),
                                        (event("pull_request", "r"), "false", False),
                                        (event("merge_group", "r"), "false", False),
                                        (event("push", "refs/heads/dev"), "true", True),
                                        (event("schedule", "r"), "false", True),
                                        (event("workflow_dispatch", "r"), "false", True)):
            with self.subTest(github=github, forge=forge):
                self.assertEqual(bool(evaluate(condition, github, {"changes": {"forge": forge}})), expected)

    def test_reports_upload_even_when_tests_fail_or_time_out(self):
        windows = read("windows-tests.yml")
        upload = windows[windows.index("- name: Upload test report and diagnostics"):]
        self.assertIn("if: always()", upload.split("\n      - ", 1)[0])
        self.assertIn("path: ci-reports/", upload)
        self.assertIn("--report-dir ci-reports", windows)
        linux = self.jobs["test"]["steps"][1]
        upload = linux[linux.index("- name: Upload test reports"):]
        self.assertIn("if: always()", upload)
        self.assertEqual(linux.count("python ci/libtest_watchdog.py"), 1)
        self.assertIn("attempt-${{ github.run_attempt }}", upload)


def steps_of(fields):
    """A job's steps as mappings, in order."""
    blocks = re.split(r"(?m)^      - ", fields["steps"][1])
    return [mapping("        " + block, 8) for block in blocks[1:]]


class StressLaneTests(unittest.TestCase):
    """The native Windows stress lane is by hand only, read-only and outside `CI result`."""

    def setUp(self):
        self.text = read("windows-stress.yml")
        self.top = mapping(self.text, 0)
        self.job = jobs_of(self.text)["stress"]
        self.steps = steps_of(self.job)

    def step(self, run_prefix):
        matches = [step for step in self.steps if scalar(step, "run").startswith(run_prefix)]
        self.assertEqual(len(matches), 1, run_prefix)
        return matches[0]

    def test_it_runs_only_when_dispatched_by_hand(self):
        triggers = nested(self.top, "on", 2)
        self.assertEqual(set(triggers), {"workflow_dispatch"})
        inputs = nested(nested(triggers, "workflow_dispatch", 4), "inputs", 6)
        self.assertEqual(set(inputs), {"tests", "repeat", "runner"})
        self.assertIn(f"(1-{stress.MAX_REPEAT})", scalar(nested(inputs, "repeat", 8), "description"))
        runner = nested(inputs, "runner", 8)
        self.assertEqual(scalar(runner, "type"), "choice")
        options = re.findall(r"^\s+- (\S+)$", runner["options"][1], re.M)
        self.assertTrue(options and all(option.startswith("windows-") for option in options), options)

    def test_it_has_read_only_permissions(self):
        self.assertEqual(nested(self.top, "permissions", 2), {"contents": ("read", "")})
        for name, fields in jobs_of(self.text).items():
            with self.subTest(job=name):
                self.assertNotIn("permissions", fields)
        self.assertNotIn("secrets.", self.text)
        self.assertNotIn(": write", self.text)

    def test_it_stays_outside_ci_and_release(self):
        for name in ("ci.yml", "release.yml", "windows-tests.yml"):
            with self.subTest(workflow=name):
                self.assertNotIn("windows-stress", read(name))
                self.assertNotIn("ci/stress.py", read(name))
        self.assertNotIn("stress", dependencies(jobs_of(read("ci.yml"))["ci-result"]))

    def test_it_builds_like_the_windows_shards_and_runs_the_stress_script(self):
        self.assertEqual(scalar(self.job, "runs-on"), "${{ inputs.runner }}")
        shards = jobs_of(read("windows-tests.yml"))["windows-build"]
        self.assertEqual(nested(self.job, "env", 6), nested(shards, "env", 6))
        self.step("python ci/windows-test-build.py")
        def cache(steps):
            return nested(next(step for step in steps if scalar(step, "uses") == "Swatinem/rust-cache@v2"), "with", 10)
        options = cache(self.steps)
        self.assertEqual(options["shared-key"], cache(steps_of(shards))["shared-key"])
        self.assertEqual(scalar(options, "save-if"), "false")
        check_args = self.step("python ci/stress.py --check-args ")
        repeat = self.step("python ci/stress.py --test ")
        self.assertLess(self.steps.index(check_args), self.steps.index(self.step("python ci/windows-test-build.py")))
        budget = int(re.search(r"--budget (\d+)", scalar(repeat, "run")).group(1))
        step_minutes = int(scalar(repeat, "timeout-minutes"))
        # The budget leaves room for the last run's deadline and for writing the report.
        self.assertLessEqual(budget + stress.RUN_DEADLINE_SECONDS + 5 * 60, step_minutes * 60)
        self.assertLess(step_minutes + 60, int(scalar(self.job, "timeout-minutes")))
        self.assertLessEqual(int(scalar(self.job, "timeout-minutes")), 360)

    def test_inputs_reach_the_scripts_through_the_environment_only(self):
        for step in self.steps:
            run = scalar(step, "run") + step.get("run", ("", ""))[1]
            with self.subTest(run=run):
                self.assertNotIn("${{", run)
        for prefix in ("python ci/stress.py --check-args ", "python ci/stress.py --test "):
            variables = nested(self.step(prefix), "env", 10)
            self.assertEqual(variables["TESTS"], ("${{ inputs.tests }}", ""))
            self.assertEqual(variables["REPEAT"], ("${{ inputs.repeat }}", ""))

    def test_reports_upload_even_when_runs_fail_or_hang(self):
        upload = next(step for step in self.steps if scalar(step, "uses") == "actions/upload-artifact@v4")
        self.assertEqual(scalar(upload, "if"), "always()")
        options = nested(upload, "with", 10)
        self.assertEqual(scalar(options, "path"), "ci-reports/")
        # Not a test-report-* name: ci/ci_summary.py and CI's report downloads never pick it up.
        self.assertTrue(scalar(options, "name").startswith("stress-report-"))
        self.assertIn("--report-dir ci-reports/stress", scalar(self.step("python ci/stress.py --test "), "run"))


class ReleaseGateTests(unittest.TestCase):
    def setUp(self):
        self.jobs = jobs_of(read("release.yml"))

    def test_publishing_needs_ci_on_the_same_commit(self):
        release, gate = self.jobs["release"], self.jobs["ci-gate"]
        self.assertTrue({"ci-gate", "build", "version"} <= dependencies(release))
        self.assertIn('run: python3 ci/await_ci.py --repo "$GITHUB_REPOSITORY" --sha "$GITHUB_SHA"', gate["steps"][1])
        self.assertNotIn("continue-on-error", gate)
        self.assertIn("actions: read", gate["permissions"][1])

    def test_no_event_publishes_without_the_gate_running(self):
        gate_if, release_if = scalar(self.jobs["ci-gate"], "if"), scalar(self.jobs["release"], "if")
        for github in (event("push", "refs/heads/dev"), event("push", "refs/tags/v1.0.0"),
                       event("workflow_dispatch", "refs/heads/dev"), event("workflow_dispatch", "refs/tags/v1.0.0")):
            for prerelease in ("true", "false"):
                publishes = evaluate(release_if, github, {"version": {"prerelease": prerelease}})
                with self.subTest(github=github, prerelease=prerelease):
                    if publishes:
                        self.assertTrue(evaluate(gate_if, github))
        self.assertFalse(re.search(r"\b(?:always|cancelled|failure)\s*\(", release_if))

    def test_release_does_not_repeat_the_ci_suites(self):
        self.assertNotIn("windows-tests", self.jobs)
        self.assertNotIn("cargo test", read("release.yml"))
        self.assertNotIn("cargo test", read("package.yml"))


if __name__ == "__main__":
    unittest.main()
