#!/usr/bin/env python3
"""Repeat exact Windows tests in fresh processes to reproduce intermittent hangs (issue #211).

    python ci/windows-test-build.py
    python ci/stress.py --repeat 50 --report-dir ci-reports/stress --test
        repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back

Each repetition runs one exact test (`<name> --exact`) as its own libtest process
under ci/libtest_watchdog.py, from the binaries ci/windows-test-build.py recorded,
as the shards' isolated tests do. Several tests (`--test` again, or names separated
by spaces or commas) are run in turn, one repetition of each per round, so a used-up
budget leaves every test with a similar number of runs.

A run that passes its deadline is a hang: the watchdog records the owned process
tree and a thread-stack dump of the test process, then stops it. Runs go on after a
failure or hang, so the counts show how often each outcome happens. `report.json`
holds every run's watchdog record plus the `stress` totals, rewritten after every
run; `summary.md` is the Markdown summary, also appended to $GITHUB_STEP_SUMMARY.

Never raise the deadline to make a hang pass: it bounds the diagnosis.
"""

import argparse
from collections import Counter
import importlib.util
import os
from pathlib import Path
import re
import statistics
import sys
import time

sys.path.insert(0, str(Path(__file__).parent))
from libtest_watchdog import Report, run_process  # noqa: E402

MAX_REPEAT = 200
MAX_TESTS = 10
# One test normally finishes in seconds; the shards' hangs ran for 10-20 minutes.
RUN_DEADLINE_SECONDS = 5 * 60
HANGS = ("timeout", "stalled")
# The job summary lists this many runs that did not pass; report.json has all of them.
MAX_LISTED = 50
COUNTED = ("passed", "failed", "hang", "crashed", "not-run")


def shards_module():
    spec = importlib.util.spec_from_file_location("shards", Path(__file__).with_name("test-shards.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_names(values):
    """Exact test names from repeated `--test` values, each split on spaces and commas."""
    names = []
    for value in values:
        for name in re.split(r"[\s,]+", value):
            if name and name not in names:
                names.append(name)
    return names


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="append", required=True,
                        help="an exact libtest name (repeatable; spaces or commas separate several)")
    parser.add_argument("--repeat", type=int, required=True, help=f"runs of each test, 1-{MAX_REPEAT}")
    parser.add_argument("--report-dir", type=Path, default=Path("ci-reports") / "stress")
    parser.add_argument("--deadline", type=float, default=RUN_DEADLINE_SECONDS,
                        help="seconds before one run's process tree is dumped and stopped")
    parser.add_argument("--budget", type=float,
                        help="seconds for all runs; a run starts only if its whole deadline fits, "
                             "the rest are reported as not run")
    parser.add_argument("--check-args", action="store_true",
                        help="only validate the arguments (before a long build), then exit")
    args = parser.parse_args(argv)
    args.tests = test_names(args.test)
    if not args.tests:
        parser.error("--test needs at least one test name")
    if len(args.tests) > MAX_TESTS:
        parser.error(f"at most {MAX_TESTS} tests, got {len(args.tests)}")
    if not 1 <= args.repeat <= MAX_REPEAT:
        parser.error(f"--repeat must be between 1 and {MAX_REPEAT}, got {args.repeat}")
    if args.deadline <= 0 or (args.budget is not None and args.budget <= 0):
        parser.error("--deadline and --budget must be positive")
    return args


def resolve(binaries, names, inventory):
    """Each name must be exactly one test of exactly one binary: (name, path, cwd)."""
    resolved = []
    for name in names:
        found = [(path, cwd) for path, cwd in binaries
                 if inventory([(path, cwd)], [name, "--exact"]).get(name)]
        if len(found) != 1:
            where = ", ".join(path.name for path, _ in found) or "no test binary"
            raise RuntimeError(f"{name}: expected exactly one test binary to have this exact test, found {where}")
        resolved.append((name, *found[0]))
    return resolved


def schedule(tests, repeat):
    """Round-robin: one repetition of every test per round."""
    return [(round_number, test) for round_number in range(1, repeat + 1) for test in tests]


def summarize_run(record, round_number, name):
    run = {"run": round_number, "test": name, "outcome": category(record["outcome"]),
           "watchdog_outcome": record["outcome"], "duration": record.get("duration"),
           "exit_code": record.get("exit_code"), "log": record.get("log")}
    for key in ("running_at_timeout", "test_deadline", "error"):
        if record.get(key):
            run[key] = record[key]
    dump = record.get("thread_dump") or {}
    if dump.get("path"):
        run["thread_dump"] = f"{dump['path']} ({dump.get('status')})"
    processes = (record.get("snapshot") or {}).get("processes") or []
    if processes:
        run["processes"] = [row.get("name") or (row.get("command") or "?").split(" ")[0] for row in processes][:20]
    messages = [test["message"] for test in record.get("tests", []) if test.get("message")]
    if messages:
        run["message"] = messages[0]
    reported = [test.get("outcome") for test in record.get("tests", []) if test.get("name") == name]
    if run["outcome"] == "passed" and reported != ["passed"]:
        # Exit 0 without a passing result line (an ignored test, unreadable output) is no pass.
        run["outcome"] = "crashed"
        run["error"] = f"exit 0, but libtest reported {reported or 'no result'} for the test"
    return run


def category(outcome):
    if outcome in HANGS:
        return "hang"
    if outcome in ("passed", "failed"):
        return outcome
    return "crashed"


def aggregate(names, runs, planned):
    """Per-test counts and pass durations; `planned` maps each test to its requested runs."""
    tests = {}
    for name in names:
        mine = [run for run in runs if run["test"] == name]
        counts = {key: sum(run["outcome"] == key for run in mine) for key in COUNTED if key != "not-run"}
        counts["not-run"] = planned[name] - len(mine)
        durations = [run["duration"] for run in mine if run["outcome"] == "passed" and run["duration"] is not None]
        timing = {}
        if durations:
            timing = {"min": min(durations), "median": round(statistics.median(durations), 3),
                      "max": max(durations)}
        tests[name] = {"planned": planned[name], "counts": counts, "passed_durations": timing}
    totals = {key: sum(test["counts"][key] for test in tests.values()) for key in COUNTED}
    if totals["failed"] or totals["hang"] or totals["crashed"]:
        outcome = "failed"
    elif totals["not-run"]:
        outcome = "incomplete"
    else:
        outcome = "passed"
    return {"outcome": outcome, "totals": totals, "tests": tests, "runs": runs}


def seconds(value):
    return "-" if value is None else f"{value:.1f}s"


def markdown(stress, metadata):
    env = metadata.get("env", {})
    lines = [f"## Windows stress: {stress['outcome']}", "",
             f"Commit `{env.get('GITHUB_SHA', 'local')}` on `{env.get('ImageOS', metadata.get('platform', '?'))}` "
             f"`{env.get('ImageVersion', '')}`, {metadata.get('git') or 'git ?'}; "
             f"{stress['repeat']} runs of each test, {stress['deadline']:.0f}s deadline per run.", "",
             "| Test | Passed | Failed | Hang | Crashed | Not run | Pass time min / median / max |",
             "| --- | ---: | ---: | ---: | ---: | ---: | --- |"]
    for name, test in stress["tests"].items():
        counts, timing = test["counts"], test["passed_durations"]
        times = " / ".join(seconds(timing.get(key)) for key in ("min", "median", "max")) if timing else "-"
        lines.append(f"| `{name}` | {' | '.join(str(counts[key]) for key in COUNTED)} | {times} |")
    problems = [run for run in stress["runs"] if run["outcome"] != "passed"]
    if problems:
        lines += ["", "| Run | Test | Outcome | Duration | Exit | Evidence |", "| ---: | --- | --- | ---: | ---: | --- |"]
        for run in problems[:MAX_LISTED]:
            evidence = [run.get("message"), run.get("test_deadline"), run.get("error"),
                        f"processes: {', '.join(run['processes'])}" if run.get("processes") else None,
                        f"log `{run['log']}`" if run.get("log") else None,
                        f"dump `{run['thread_dump']}`" if run.get("thread_dump") else None]
            text = "; ".join(str(item).replace("|", "\\|").replace("\n", " ") for item in evidence if item)
            lines.append(f"| {run['run']} | `{run['test']}` | {run['watchdog_outcome']} | {seconds(run['duration'])} "
                         f"| {run['exit_code']} | {text} |")
        if len(problems) > MAX_LISTED:
            lines += ["", f"{len(problems) - MAX_LISTED} more runs did not pass; `report.json` lists them all."]
    if stress["totals"]["not-run"]:
        lines += ["", f"The budget ran out: {stress['totals']['not-run']} runs did not start."]
    lines += ["", "Details: `report.json` (every run's watchdog record) and `logs/` in the stress report artifact."]
    return "\n".join(lines) + "\n"


def run_stress(binaries, args, inventory, runner=run_process, clock=time.monotonic):
    tests = resolve(binaries, args.tests, inventory)
    report = Report("stress", args.report_dir)
    planned = {name: args.repeat for name in args.tests}
    started = clock()
    runs = []
    for round_number, (name, path, cwd) in schedule(tests, args.repeat):
        # Only start a run that can have its whole deadline: a cut-short run would look like a hang.
        if args.budget is not None and args.budget - (clock() - started) < args.deadline:
            print(f"::warning title=stress: budget used up::{len(runs)} of "
                  f"{sum(planned.values())} runs started", flush=True)
            break
        print(f"[stress] run {round_number}/{args.repeat}: {name}", flush=True)
        record = runner(report, f"run {round_number}: {name}", [path, "--nocapture", name, "--exact"], cwd,
                        binary=path.name, kind="stress", expected=Counter({name: 1}), deadline=args.deadline)
        runs.append(summarize_run(record, round_number, name))
        # Keep the totals current, so a report cut short by the step timeout still has them.
        report.data["stress"] = {**aggregate(args.tests, runs, planned), "outcome": "running"}
        report.write()
    stress = aggregate(args.tests, runs, planned)
    stress.update(repeat=args.repeat, deadline=args.deadline, budget=args.budget)
    report.data["stress"] = stress
    report.finish(stress["outcome"])
    summary = markdown(stress, report.data["metadata"])
    (Path(args.report_dir) / "summary.md").write_text(summary, encoding="utf-8")
    step_summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if step_summary:
        with open(step_summary, "a", encoding="utf-8") as handle:
            handle.write(summary)
    print(summary, flush=True)
    return 0 if stress["outcome"] == "passed" else 1


def main(argv=None):
    args = parse_args(argv)
    if args.check_args:
        print(f"[stress] {args.repeat} runs of each of {len(args.tests)} tests: {', '.join(args.tests)}")
        return 0
    shards = shards_module()
    return run_stress(shards.load_binaries(), args, shards.inventory)


if __name__ == "__main__":
    sys.exit(main())
