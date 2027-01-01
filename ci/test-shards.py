#!/usr/bin/env python3
"""Run Cargo's precompiled Windows test binaries in complete, disjoint shards.

Cargo builds all targets once in ci/windows-test-build.py. Every shard downloads
that same artifact and uses the original libtest harness without recompiling.

Each libtest process runs under ci/libtest_watchdog.py: the whole shard has a
budget that ends before the Actions step timeout, and a process with no test
starting or finishing for STALL_SECONDS is stopped. Either way the owned process
tree is recorded and stopped, and ci-reports/<shard>/ names the unfinished tests.
"""

import argparse
from collections import Counter
import json
import re
from pathlib import Path
import subprocess
import sys
import time

from libtest_watchdog import Report, run_process

# windows-tests.yml gives the shard step 20 minutes; stop early enough to write
# diagnostics and let the upload step run. Never raise these to hide a hang.
SHARD_BUDGET_SECONDS = 18 * 60
STALL_SECONDS = 10 * 60
LIST_TIMEOUT_SECONDS = 120


GIT_FIRST = [f"git::{letter}" for letter in "abcdefghijklm"]
REPO_A_C = [f"repo::{letter}" for letter in "abc"]
REPO_D_F = [f"repo::{letter}" for letter in "def"]
REPO_G_M = [f"repo::{letter}" for letter in "ghijklm"]
REPO_N_P = [f"repo::{letter}" for letter in "nop"]
REPO_Q_R = [f"repo::{letter}" for letter in "qr"]
REPO_S = ["repo::s"]
REPO_A_S = REPO_A_C + REPO_D_F + REPO_G_M + REPO_N_P + REPO_Q_R + REPO_S

# Core tests that run on the lighter repo-g-m runner instead, in its parallel process, to
# balance shard durations (docs/ci-speed.md). This is scheduling only, not isolation.
CORE_ON_REPO_G_M = [
    "standalone::",
    "parallel_bisect::tests::finds_the_first_bad_commit_with_any_parallelism",
    "app::palette::tests::thousands_of_branches_open_and_filter_quickly",
]
# The same on repo-s: parked merges flush every file and folder for real, which takes minutes
# on Windows runners.
CORE_ON_REPO_S = ["resolver::park::"]
CORE_ELSEWHERE = CORE_ON_REPO_G_M + CORE_ON_REPO_S

# Tests that run alone in their own libtest process, per shard. An entry needs a documented
# cause that is still valid, written next to it; a timing workaround whose cause is fixed goes
# back into the parallel process. None is needed now: docs/ci.md (Isolated and serial Windows
# tests) lists the former entries and the fixes that let them return.
ISOLATED = {}

# Test groups that run one test at a time in their own libtest process, per shard.
SERIAL_GROUPS = {
    # Of the tests CI runs, only these start the PowerShell reference reader they compare the
    # native policy protocol with (`windows_metadata/script.rs`). Each run compiles its policy
    # type with Add-Type under a 20-second child bound. The production helper that did the same
    # until #266 exceeded it on loaded runners (#211, run 44774004162), and in serial runs too
    # (docs/ci.md), so no other test thread may load the runner meanwhile. The rest of
    # standalone:: is in-process (#266).
    "repo-g-m": [
        "standalone::windows_metadata::native_equivalence_tests::",
        "standalone::windows_metadata::native_refusal_tests::",
    ],
}


def separate(shard):
    """--skip arguments for the tests a shard runs in its isolated and serial processes."""
    return [arg for name in [*ISOLATED.get(shard, []), *SERIAL_GROUPS.get(shard, [])]
            for arg in ("--skip", name)]


# libtest accepts multiple substring includes and --skip exclusions.
# Catch-all shards ensure new or unusually named tests cannot silently disappear.
SHARDS = {
    "git-a-m": [*GIT_FIRST, *separate("git-a-m")],
    "git-rest": [
        "git::", *[arg for p in GIT_FIRST for arg in ("--skip", p)], *separate("git-rest"),
    ],
    "repo-a-c": [*REPO_A_C, "--skip", "git::", *separate("repo-a-c")],
    "repo-d-f": [*REPO_D_F, "--skip", "git::", *separate("repo-d-f")],
    "repo-g-m": [*REPO_G_M, *CORE_ON_REPO_G_M, "--skip", "git::", *separate("repo-g-m")],
    "repo-n-p": [*REPO_N_P, "--skip", "git::", *separate("repo-n-p")],
    "repo-q-r": [*REPO_Q_R, "--skip", "git::", *separate("repo-q-r")],
    "repo-s": [*REPO_S, *CORE_ON_REPO_S, "--skip", "git::", *separate("repo-s")],
    "repo-rest": [
        "repo::",
        "--skip", "git::",
        *[arg for p in REPO_A_S for arg in ("--skip", p)],
        *separate("repo-rest"),
    ],
    "core": [
        "--skip", "git::",
        "--skip", "repo::",
        *[arg for p in CORE_ELSEWHERE for arg in ("--skip", p)],
        *separate("core"),
    ],
}


def load_binaries():
    root = Path.cwd().resolve()
    manifest = json.loads((root / "ci" / "test-binaries.json").read_text())
    binaries = []
    for entry in manifest["binaries"]:
        path = (root / entry["path"]).resolve()
        cwd = (root / entry["cwd"]).resolve()
        if not path.is_relative_to(root) or not path.is_file():
            raise RuntimeError(f"Missing or unexpected test executable: {path}")
        if not cwd.is_relative_to(root) or not cwd.is_dir():
            raise RuntimeError(f"Missing or unexpected test working directory: {cwd}")
        binaries.append((path, cwd))
    if not binaries:
        raise RuntimeError("No test binaries in the Windows build artifact")
    return binaries


def inventory(binaries, filters):
    tests = Counter()
    for path, cwd in binaries:
        result = subprocess.run(
            [str(path), "--list", *filters],
            cwd=cwd,
            check=True,
            timeout=LIST_TIMEOUT_SECONDS,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        tests.update(
            line.rsplit(": ", 1)[0]
            for line in result.stdout.splitlines()
            if line.endswith((": test", ": benchmark"))
        )
    return tests


def isolated_inventory(binaries, shard):
    tests = Counter()
    for name in ISOLATED.get(shard, []):
        selected = inventory(binaries, [name, "--exact"])
        if selected != Counter({name: 1}):
            raise RuntimeError(f"Isolated test not found exactly once: {name}: {selected}")
        tests.update(selected)
    return tests


def serial_filters(shard, group):
    # Isolated tests inside a serial feature group must not be run twice.
    return [group, *[arg for name in ISOLATED.get(shard, [])
                     if name.startswith(group) for arg in ("--skip", name)]]


def serial_inventory(binaries, shard):
    tests = Counter()
    for group in SERIAL_GROUPS.get(shard, []):
        selected = inventory(binaries, serial_filters(shard, group))
        if not selected:
            raise RuntimeError(f"Serial test group is empty: {group}")
        if tests & selected:
            raise RuntimeError(f"Serial test groups overlap: {group}")
        tests.update(selected)
    return tests


# These declarations or their owning test modules have #[cfg(unix)].
WINDOWS_INACTIVE_RENAMES = {
    'git::bundles::tests::format::partial_clone_export_never_fetches_promised_blobs',
    'git::bundles::tests::verification::old_git_verification_is_fail_closed_for_promisor_or_unreadable_configuration',
    'git::bundles::tests::verification::verification_streams_only_the_validated_header_and_keeps_the_old_git_fallback',
    'git::drafts::tests::index_safety::configured_filters_hooks_fsmonitor_and_signing_never_run_for_drafts_or_recovery',
    'git::drafts::tests::index_safety::private_index_preserves_racy_content_checks_across_timestamp_boundaries',
    'git::drafts::tests::path_safety::changed_symlinks_and_conflicted_indexes_fail_without_following_targets_or_touching_index',
    'git::drafts::tests::path_safety::ignored_rule_read_warnings_fail_closed_before_any_version_is_published',
    'git::drafts::tests::path_safety::missing_paths_below_symlinks_fail_closed_and_do_not_publish_deletions',
    'git::drafts::tests::path_safety::typed_remote_reader_quotes_paths_and_never_confuses_links_with_missing_files',
    'git::drafts::tests::retention::retention_expires_owned_refs_with_cas_and_preserves_unknown_versions',
    'git::drafts::tests::retention::tree_roots_survive_gc_restart_and_do_not_change_history_branches_reflog_or_normal_push',
    'git::external_tool::tests::real::diff::a_diff_tool_that_fails_or_has_nothing_to_show_says_so',
    'git::external_tool::tests::real::diff::a_preset_runs_its_program_with_the_files',
    'git::external_tool::tests::real::diff::a_renamed_file_is_shown_against_what_it_was',
    'git::external_tool::tests::real::diff::the_diff_tool_is_shown_each_kind_of_change',
    'git::file_comparison::tests::paths::link_targets_and_binary_versions_are_read_without_following_links',
    'git::file_comparison::tests::paths::raw_non_utf8_paths_stay_distinct_and_literal_folders_do_not_expand_globs',
    'repo::tests::authentication_integration::an_editor_command_with_arguments_is_run_with_the_path_as_one_argument',
}


def verify_renamed_tests(full, tables, inactive=()):
    """Bind documented decompositions to actual libtest discovery, without running tests."""
    for path, expected in tables:
        pairs = re.findall(r"^\| `([^`]+)` \| `([^`]+)` \|$", path.read_text(), re.M)
        if len(pairs) != expected:
            raise RuntimeError(f"Incomplete rename inventory: {path}: {len(pairs)} != {expected}")
        for previous, current in pairs:
            if current in inactive:
                if full[previous] or full[current]:
                    raise RuntimeError(f"Platform-gated migration unexpectedly present: {current}")
                continue
            if previous == current or full[current] != 1 or full[previous]:
                raise RuntimeError(f"Test migration missing, duplicated or stale: {previous} -> {current}")
    print(f"Verified {sum(count for _, count in tables)} documented test migrations", flush=True)


def verify_partition(binaries):
    full = inventory(binaries, [])
    if not full:
        raise RuntimeError("No tests found; refusing an empty partition")
    verify_renamed_tests(full, [(Path("src/git/maintenance-198.md"), 93),
                                (Path("src/repo/maintenance-198.md"), 39)],
                         WINDOWS_INACTIVE_RENAMES if sys.platform == "win32" else ())
    assigned = Counter()
    counts = {}
    for shard, filters in SHARDS.items():
        tests = inventory(binaries, filters)
        isolated = isolated_inventory(binaries, shard)
        serial = serial_inventory(binaries, shard)
        if tests & isolated or tests & serial or isolated & serial:
            raise RuntimeError(f"Parallel, isolated and serial tests overlap: {shard}")
        tests.update(isolated)
        tests.update(serial)
        if not tests:
            raise RuntimeError(f"Shard {shard} has no tests")
        overlap = assigned & tests
        if overlap:
            raise RuntimeError(f"Tests assigned to multiple shards: {dict(overlap)}")
        assigned.update(tests)
        counts[shard] = tests.total()
    if assigned != full:
        raise RuntimeError(
            f"Partition differs from full Windows test suite: "
            f"missing={dict(full - assigned)}, extra={dict(assigned - full)}"
        )
    print(f"Verified complete, disjoint partition: {counts}; total={full.total()}", flush=True)


def shard_processes(binaries, shard):
    """Every libtest process of a shard, in run order, with the tests it must run."""
    filters = SHARDS[shard]
    for path, cwd in binaries:
        selected = inventory([(path, cwd)], filters)
        if selected:
            yield (f"{path.name}: {shard}", path, cwd, "parallel", selected,
                   ["--nocapture", *filters])
    for group in SERIAL_GROUPS.get(shard, []):
        for path, cwd in binaries:
            group_filters = serial_filters(shard, group)
            selected = inventory([(path, cwd)], group_filters)
            if selected:
                yield (f"{path.name}: serial {group}", path, cwd, "serial", selected,
                       ["--nocapture", *group_filters, "--test-threads=1"])
    for name in ISOLATED.get(shard, []):
        for path, cwd in binaries:
            selected = inventory([(path, cwd)], [name, "--exact"])
            if selected:
                yield (f"{path.name}: isolated {name}", path, cwd, "isolated", selected,
                       ["--nocapture", name, "--exact"])


def run_shard(binaries, shard, report_dir, budget=SHARD_BUDGET_SECONDS, stall=STALL_SECONDS):
    print(f"Running precompiled Windows test shard {shard} (budget {budget:.0f}s, "
          f"no-progress limit {stall:.0f}s)", flush=True)
    report = Report(shard, report_dir)
    started = time.monotonic()
    ran = 0
    for label, path, cwd, kind, selected, arguments in shard_processes(binaries, shard):
        remaining = budget - (time.monotonic() - started)
        if remaining <= 0:
            print(f"::error title=watchdog: shard budget exhausted::{shard}: {label} did not start", flush=True)
            report.finish("timeout")
            return 1
        print(f"{label}: {selected.total()} tests", flush=True)
        record = run_process(report, label, [path, *arguments], cwd, binary=path.name, kind=kind,
                             expected=selected, deadline=remaining, stall=stall)
        if record["outcome"] != "passed":
            report.finish(record["outcome"])
            return record["exit_code"] or 1
        ran += selected.total()

    if not ran:
        raise RuntimeError(f"Refusing empty shard {shard}")
    report.finish("passed")
    print(f"Passed {ran} tests in {shard}", flush=True)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", nargs="?", choices=SHARDS)
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--report-dir", type=Path, default=Path("ci-reports"),
                        help="the shard's report goes to <dir>/<shard>/")
    args = parser.parse_args()
    if not args.check_only and args.shard is None:
        parser.error("choose a shard or use --check-only")

    binaries = load_binaries()
    if args.check_only:
        verify_partition(binaries)
        return 0
    return run_shard(binaries, args.shard, args.report_dir / args.shard)


if __name__ == "__main__":
    sys.exit(main())
