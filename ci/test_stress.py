"""Argument handling, scheduling and aggregation of ci/stress.py (issue #211).

Synthetic watchdog records are checked first; the one real-process test starts only
its own fake libtest children, through the watchdog's owned process container.
"""

from collections import Counter
import json
import os
from pathlib import Path
import sys
import tempfile
import textwrap
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent))
import stress  # noqa: E402

STACK = "repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back"
LANE = "repo::test_lane::tests::testing_up_to_a_commit_starts_at_the_base"


def fake_inventory(tests_by_binary):
    def inventory(binaries, filters):
        (path, _), = binaries
        name = filters[0]
        self_check = filters[1:] == ["--exact"]
        assert self_check, filters
        return Counter({name: 1}) if name in tests_by_binary.get(path.name, ()) else Counter()
    return inventory


def record(outcome, duration=1.0, name=STACK, **extra):
    tests = [{"binary": "gitcraft-1.exe", "name": name, "outcome": outcome}] if outcome in ("passed", "failed") else []
    return {"outcome": outcome, "duration": duration, "exit_code": 0 if outcome == "passed" else 101,
            "log": "logs/00-run.log", "tests": tests, **extra}


class ArgumentTests(unittest.TestCase):
    def parse(self, *argv):
        return stress.parse_args(list(argv))

    def test_names_split_on_spaces_and_commas_without_duplicates(self):
        args = self.parse("--test", f"{STACK} {LANE},{STACK}", "--test", f"\n{LANE}\n", "--repeat", "3")
        self.assertEqual(args.tests, [STACK, LANE])
        self.assertEqual(args.repeat, 3)
        self.assertEqual(args.deadline, stress.RUN_DEADLINE_SECONDS)
        self.assertIsNone(args.budget)

    def test_repeat_count_tests_and_limits_are_bounded(self):
        for argv in (["--test", STACK, "--repeat", "0"],
                     ["--test", STACK, "--repeat", str(stress.MAX_REPEAT + 1)],
                     ["--test", STACK, "--repeat", "-1"],
                     ["--test", " , ", "--repeat", "1"],
                     ["--repeat", "1"],
                     ["--test", STACK],
                     ["--test", " ".join(f"t{i}" for i in range(stress.MAX_TESTS + 1)), "--repeat", "1"],
                     ["--test", STACK, "--repeat", "1", "--deadline", "0"],
                     ["--test", STACK, "--repeat", "1", "--budget", "-5"]):
            with self.subTest(argv=argv), patch("sys.stderr"), self.assertRaises(SystemExit):
                self.parse(*argv)
        self.assertEqual(self.parse("--test", STACK, "--repeat", str(stress.MAX_REPEAT)).repeat, stress.MAX_REPEAT)


class ResolveTests(unittest.TestCase):
    binaries = [(Path("gitcraft-1.exe"), Path(".")), (Path("integration-2.exe"), Path("tests"))]

    def test_each_name_resolves_to_its_one_binary(self):
        inventory = fake_inventory({"gitcraft-1.exe": {STACK, LANE}, "integration-2.exe": {"other"}})
        resolved = stress.resolve(self.binaries, [LANE, "other"], inventory)
        self.assertEqual(resolved, [(LANE, *self.binaries[0]), ("other", *self.binaries[1])])

    def test_missing_or_ambiguous_names_fail_before_any_run(self):
        inventory = fake_inventory({"gitcraft-1.exe": {STACK}, "integration-2.exe": {STACK}})
        with self.assertRaisesRegex(RuntimeError, "found gitcraft-1.exe, integration-2.exe"):
            stress.resolve(self.binaries, [STACK], inventory)
        with self.assertRaisesRegex(RuntimeError, "found no test binary"):
            stress.resolve(self.binaries, ["repo::stack"], inventory)

    def test_rounds_run_every_test_once_before_the_next_round(self):
        self.assertEqual(stress.schedule(["a", "b"], 2), [(1, "a"), (1, "b"), (2, "a"), (2, "b")])


class AggregateTests(unittest.TestCase):
    def runs(self, *outcomes, name=STACK):
        return [stress.summarize_run(record(outcome, duration=float(i + 1), name=name), i + 1, name)
                for i, outcome in enumerate(outcomes)]

    def test_outcomes_are_counted_by_kind_with_pass_durations(self):
        runs = self.runs("passed", "passed", "failed", "timeout", "stalled", "crashed", "launch-error", "passed")
        result = stress.aggregate([STACK], runs, {STACK: 8})
        self.assertEqual(result["outcome"], "failed")
        self.assertEqual(result["tests"][STACK]["counts"],
                         {"passed": 3, "failed": 1, "hang": 2, "crashed": 2, "not-run": 0})
        self.assertEqual(result["tests"][STACK]["passed_durations"], {"min": 1.0, "median": 2.0, "max": 8.0})
        self.assertEqual(result["totals"]["hang"], 2)
        self.assertEqual([run["watchdog_outcome"] for run in runs if run["outcome"] == "hang"], ["timeout", "stalled"])

    def test_all_passed_complete_and_incomplete(self):
        self.assertEqual(stress.aggregate([STACK], self.runs("passed", "passed"), {STACK: 2})["outcome"], "passed")
        incomplete = stress.aggregate([STACK, LANE], self.runs("passed"), {STACK: 2, LANE: 2})
        self.assertEqual(incomplete["outcome"], "incomplete")
        self.assertEqual(incomplete["tests"][STACK]["counts"]["not-run"], 1)
        self.assertEqual(incomplete["tests"][LANE]["counts"]["not-run"], 2)
        self.assertEqual(incomplete["tests"][LANE]["passed_durations"], {})

    def test_hang_evidence_is_kept_per_run(self):
        hang = record("timeout", 300.0, running_at_timeout=[STACK], test_deadline="[hang-deadline stage=rebase]",
                      thread_dump={"status": "captured", "path": "03-stacks.dmp"},
                      snapshot={"processes": [{"name": "gitcraft-1.exe"}, {"command": "git rebase --continue"}]},
                      tests=[{"name": STACK, "message": "not used"}])
        run = stress.summarize_run(hang, 4, STACK)
        self.assertEqual(run["thread_dump"], "03-stacks.dmp (captured)")
        self.assertEqual(run["processes"], ["gitcraft-1.exe", "git"])
        self.assertEqual(run["running_at_timeout"], [STACK])
        self.assertEqual(run["message"], "not used")
        failed = stress.summarize_run(record("failed", tests=[{"name": STACK}, {"name": STACK, "message": "boom"}]),
                                      1, STACK)
        self.assertEqual(failed["message"], "boom")
        self.assertNotIn("thread_dump", failed)

    def test_exit_zero_without_a_passing_result_is_not_a_pass(self):
        for tests, reported in (([{"name": STACK, "outcome": "ignored"}], "['ignored']"), ([], "no result")):
            run = stress.summarize_run({**record("passed"), "tests": tests}, 1, STACK)
            with self.subTest(tests=tests):
                self.assertEqual((run["outcome"], run["watchdog_outcome"]), ("crashed", "passed"))
                self.assertIn(reported, run["error"])
        self.assertEqual(stress.summarize_run(record("passed"), 1, STACK)["outcome"], "passed")

    def test_markdown_lists_counts_and_every_non_passing_run(self):
        runs = self.runs("passed", "timeout")
        runs[1].update(thread_dump="01-stacks.dmp (captured)", processes=["git"], message="a | b")
        result = stress.aggregate([STACK], runs, {STACK: 3})
        result.update(repeat=3, deadline=300.0, budget=None)
        text = stress.markdown(result, {"git": "git version 2.47", "env": {"GITHUB_SHA": "abc"}})
        self.assertIn("## Windows stress: failed", text)
        self.assertIn(f"| `{STACK}` | 1 | 0 | 1 | 0 | 1 | 1.0s / 1.0s / 1.0s |", text)
        self.assertIn("| 2 | `" + STACK + "` | timeout | 2.0s | 101 | a \\| b; processes: git; "
                      "log `logs/00-run.log`; dump `01-stacks.dmp (captured)` |", text)
        self.assertIn("1 runs did not start", text)
        self.assertIn("Commit `abc`", text)
        self.assertNotIn("more runs did not pass", text)

    def test_markdown_lists_a_bounded_number_of_runs(self):
        count = stress.MAX_LISTED + 7
        result = stress.aggregate([STACK], self.runs(*["failed"] * count), {STACK: count})
        result.update(repeat=count, deadline=300.0, budget=None)
        text = stress.markdown(result, {})
        self.assertEqual(text.count("| failed |"), stress.MAX_LISTED)
        self.assertIn("7 more runs did not pass; `report.json` lists them all.", text)


class RunStressTests(unittest.TestCase):
    binaries = [(Path("gitcraft-1.exe"), Path("."))]

    def run_stress(self, folder, outcomes, argv, clock=None):
        args = stress.parse_args(["--report-dir", folder, *argv])
        calls = []

        def runner(report, label, command, cwd, **options):
            calls.append((label, command, options))
            # The runs before this one are already on disk, with their totals.
            if len(calls) > 1:
                written = json.loads((Path(folder) / "report.json").read_text(encoding="utf-8"))["stress"]
                self.assertEqual((written["outcome"], len(written["runs"])), ("running", len(calls) - 1))
            outcome = outcomes[len(calls) - 1]
            result = {**record(outcome, name=command[2]), "label": label}
            report.add(result)
            return result

        inventory = fake_inventory({"gitcraft-1.exe": {STACK, LANE}})
        summary = Path(folder) / "step-summary.md"
        with patch.dict(os.environ, {"GITHUB_STEP_SUMMARY": str(summary)}), patch("sys.stdout"):
            status = stress.run_stress(self.binaries, args, inventory, runner=runner,
                                       **({"clock": clock} if clock else {}))
        report = json.loads((Path(folder) / "report.json").read_text(encoding="utf-8"))
        return status, calls, report, summary.read_text(encoding="utf-8")

    def test_every_run_is_a_fresh_exact_process_and_failures_do_not_stop_the_loop(self):
        with tempfile.TemporaryDirectory() as folder:
            status, calls, report, summary = self.run_stress(
                folder, ["passed", "timeout", "passed", "failed"], ["--test", f"{STACK} {LANE}", "--repeat", "2"])
            self.assertEqual(status, 1)
            self.assertEqual([label for label, _, _ in calls],
                             [f"run 1: {STACK}", f"run 1: {LANE}", f"run 2: {STACK}", f"run 2: {LANE}"])
            label, command, options = calls[1]
            self.assertEqual(command, [Path("gitcraft-1.exe"), "--nocapture", LANE, "--exact"])
            self.assertEqual(options["expected"], Counter({LANE: 1}))
            self.assertEqual(options["deadline"], stress.RUN_DEADLINE_SECONDS)
            self.assertEqual(report["outcome"], "failed")
            self.assertEqual(len(report["processes"]), 4)
            self.assertEqual(report["stress"]["totals"],
                             {"passed": 2, "failed": 1, "hang": 1, "crashed": 0, "not-run": 0})
            self.assertEqual((Path(folder) / "summary.md").read_text(encoding="utf-8"), summary)
            self.assertIn("## Windows stress: failed", summary)

    def test_all_passing_runs_succeed(self):
        with tempfile.TemporaryDirectory() as folder:
            status, calls, report, _ = self.run_stress(folder, ["passed"] * 3, ["--test", STACK, "--repeat", "3"])
            self.assertEqual((status, len(calls), report["outcome"]), (0, 3, "passed"))

    def test_a_run_starts_only_when_its_whole_deadline_fits_the_budget(self):
        ticks = iter([0, 0, 50, 100, 150])
        with tempfile.TemporaryDirectory() as folder:
            status, calls, report, summary = self.run_stress(
                folder, ["passed"] * 5, ["--test", STACK, "--repeat", "5", "--deadline", "60", "--budget", "150"],
                clock=lambda: next(ticks))
            # Started at 0 and 50; at 100 only 50 s are left, less than one 60 s deadline.
            self.assertEqual(len(calls), 2)
            self.assertEqual(status, 1)
            self.assertEqual(report["outcome"], "incomplete")
            self.assertEqual(report["stress"]["totals"]["not-run"], 3)
            self.assertIn("3 runs did not start", summary)


@unittest.skipIf(sys.platform == "win32", "the fake libtest binary is a shebang script")
class RealProcessTests(unittest.TestCase):
    def test_a_hanging_run_is_stopped_at_its_deadline_and_reported(self):
        with tempfile.TemporaryDirectory() as folder:
            binary = Path(folder) / "fake-libtest"
            binary.write_text(textwrap.dedent(f"""\
                #!{sys.executable}
                import sys, time
                name = sys.argv[2]
                print("running 1 test", flush=True)
                print(f"test {{name}} ... ", end="", flush=True)
                if name == "hangs":
                    time.sleep(60)
                print("ok", flush=True)
                """), encoding="utf-8")
            binary.chmod(0o755)
            args = stress.parse_args(["--test", "passes hangs", "--repeat", "1", "--deadline", "3",
                                      "--report-dir", str(Path(folder) / "report")])
            inventory = fake_inventory({"fake-libtest": {"passes", "hangs"}})
            with patch.dict(os.environ, {"GITHUB_STEP_SUMMARY": ""}), patch("sys.stdout"):
                status = stress.run_stress([(binary, Path(folder))], args, inventory)
            self.assertEqual(status, 1)
            report = json.loads((Path(folder) / "report" / "report.json").read_text(encoding="utf-8"))
            counts = {name: test["counts"] for name, test in report["stress"]["tests"].items()}
            self.assertEqual(counts["passes"]["passed"], 1)
            self.assertEqual(counts["hangs"]["hang"], 1)
            hang = report["stress"]["runs"][1]
            self.assertEqual((hang["watchdog_outcome"], hang["running_at_timeout"]), ("timeout", ["hangs"]))
            self.assertLess(hang["duration"], 30)
            self.assertTrue((Path(folder) / "report" / "summary.md").is_file())


if __name__ == "__main__":
    unittest.main()
