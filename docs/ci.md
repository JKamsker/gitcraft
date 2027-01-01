# CI and releases

Green CI on a pull request should predict a green `dev` build and release
([issue #211](https://github.com/JKamsker/gitcraft/issues/211)). This page covers
what runs, what is required, and how to handle a failure.

## One verification contract

`.github/workflows/ci.yml` is the only place verification is defined. It runs for
pull requests (the merge commit), merge-queue candidates (`merge_group`), pushes to
`dev`/`master`/`main` and `v*` tags, nightly on `dev`, and by hand.

| Stage | Jobs |
| --- | --- |
| Fast preflight | `rust-file-size / check` (tooling tests, file-size, complexity-policy, and architecture fitness gates), `lint` (rustfmt, strict Clippy for every package, and again for the app without its default features), `windows-clippy` (strict Windows Clippy for every package, parallel with the test build) |
| Correctness matrix | `test (ubuntu-22.04)`, `test (ubuntu-latest)`, the Windows build plus ten complete, disjoint shards (`windows-tests.yml`) aggregated as `test (windows-latest)`, and `recovery recording (ubuntu-latest | windows-latest)`: the parking recovery harness (`src/resolver/park/checks/`, built with `--cfg recovery_recording`, own cache) with real kill-and-restart of an owned child (#205). The Ubuntu `test` jobs also run `ci/power_cut.py`: parked merges on an ext4 image that loses power at each kind of step. The Windows `recovery recording` job also runs `ci/windows_volumes.py`: parked merges on ReFS, FAT32 and exFAT virtual disks |
| Release smoke | `package-version` computes a dev prerelease version the way Release does. `package-smoke` builds the Windows zip and installer, the tarball, AppImage, `.deb` and `.rpm` through `package.yml`, the workflow Release builds with. |
| Live services | `forges`: real Forgejo and Gitea, run for changes to `src/forge/`, `ci/forge-server.sh`, `Cargo.lock` or `ci.yml` (`ci/changed_paths.py`), nightly, and by hand |
| Required check | `CI result`: fails unless every job succeeded. Only `forges` may be skipped. |

`CI result` and `test (windows-latest)` also run after a failed, skipped or cancelled
dependency, and fail on it: a required check that is *skipped* counts as passing. A
cancelled job is reported as cancelled, not as a test failure, and never as green.
`ci/require_results.py` implements this and `ci/test_ci_gates.py` tests it.

There is one exception. When a pull request's run is cancelled before the jobs they need
have finished, these two jobs do not start, because a job that waits for a runner keeps
the run of the newer push waiting too. GitHub then lists them as cancelled, with the
unevaluated `name:` expression as their name. That looks odd, but it is intended: the
cancelled run reports no `CI result`, neither passed nor skipped, so the commit cannot
be merged on the strength of it. If an earlier run of the same commit was green, that
run's `CI result` still counts, as it does for any commit that was tested against an
older `dev`. The merge queue or "require branches to be up to date" covers that.

A job that hits its time limit also counts as cancelled. On a pull request,
`CI result (cancelled)` then runs and fails. Push again or re-run the jobs to get
`CI result`.

A newer push to a pull request cancels the older commit's run. Merge-queue
candidates, pushes, nightlies and manual runs each get their own concurrency group
(the commit), so they never cancel each other.

### Release

`.github/workflows/release.yml` repeats no tests. Its `CI passed for this commit`
job (`ci/await_ci.py`) waits for a CI run of `ci.yml` with the **same head SHA**
from a `push` or `merge_group` event. That run's `CI result` must succeed.
Such a run used that commit's own workflow files. Runs for other SHAs, pull-request
merge commits and other workflow revisions never count. The packages come from
`package.yml`, the same workflow the PR smoke runs. Versions and the RPM form
(`0.3.4-dev.6` → `0.3.4~dev.6`) come from `ci/release_version.py`.
`ci/test_release_version.py` keeps the historical `invalid version "0.3.4-dev.6"`
failure as a fixture.

Workflow-level tests pin all of this: `ci/test_workflow_gates.py` (every job
depends on the size gate, no softened or retargeted required commands, every CI
job required by `CI result`) and `ci/test_workflow_policy.py` (triggers,
concurrency evaluated for concrete events, conditional jobs, release gating, and
the [Windows stress lane](#windows-stress-lane) staying manual, read-only and
outside `CI result`).

## Merge queue and branch protection (repository settings)

These are repository settings, not files. An admin enables them for `dev` under
Settings › Rules (or Branches):

1. Require a pull request before merging, and block force pushes and deletions.
2. Require status checks to pass, with **`CI result`** as the required check.
   You can keep `test (windows-latest)` and `test (ubuntu-latest)` required too,
   since their names are unchanged. Turn on "require branches to be up to date" if
   the merge queue is not used.
3. Require a merge queue: merge method of your choice, build concurrency 1–5,
   "only merge non-failing pull requests", and a status check timeout of about
   180 minutes. `ci.yml` runs on `merge_group`, so the required check reports on
   the exact candidate.
4. Do not allow bypassing these rules, except for a documented emergency
   override. After such a push, the `push` CI run on `dev` is the follow-up
   validation, and Release still waits for it.

Verify the result with an account that can read rulesets (`gh api
repos/JKamsker/gitcraft/rulesets`). Then open two pull requests that are each green
alone but incompatible together, and check that the queue rejects the second one.

## Before you push

```sh
python3 ci/check.py                     # CI's gates + compile every test target
python3 ci/check.py --test repo::stack  # + focused tests for what you changed
python3 ci/check.py --full              # + the whole suite
```

These are the exact commands CI runs (`ci/test_check.py` pins them), with one
local difference: CI's architecture baseline-growth check compares the GitHub
event's range (`arch_baseline.py --event-range`), while `check.py` compares the
committed `HEAD` with its merge base with `dev` (`--base`). The default target is
`dev` of the remote that points at `JKamsker/gitcraft` (`origin` or `fork`), else
`origin/dev`; pass `--base <ref>` for another one, and fetch it first. Cargo runs at
the lowest priority. On Windows, run the CI shards natively with
`python ci/windows-test-build.py`, `python ci/test-shards.py --check-only` and
`python ci/test-shards.py <shard>`.

## When a job fails

Read the failure before you edit anything:

1. Open the exact failed job: `gh run view <run-id> -R JKamsker/gitcraft --log-failed`,
   or the `CI result` job's summary, which lists every failure with its class:
   `deterministic-regression`, `timeout-or-hang`, `infrastructure-or-environment`,
   `possible-flaky` or `unknown`.
2. Download the reports: `gh run download <run-id> -R JKamsker/gitcraft -p 'test-report-*'`.
   Each `report.json`/`junit.xml` gives per-test outcomes, panic messages (or, for a
   test that returned `Err`, its `Error: …` line, which `--nocapture` prints without
   the test's name and libtest's own `failures:` list then omits), SHA,
   attempt, runner image, and Git and rustc versions. On a watchdog timeout it
   also holds the running and unfinished tests and a snapshot of the owned process
   tree (command lines of stuck `git`/PowerShell children). `logs/` has each
   process's capped, redacted output.
3. Reproduce it locally with the same filter (`cargo test --locked <name> -- --exact`,
   or the shard on Windows). Make a scoped fix, rerun `python3 ci/check.py`, then
   push once.
4. A re-run that passes is evidence of intermittency, not of harmlessness. Say
   which kind of evidence you have: a source fix, or a no-change retry. The summary
   keeps the failed attempt and marks the test `possible-flaky`.

### Windows hang diagnostics

`ci/test-shards.py` runs every libtest process under `ci/libtest_watchdog.py`.
Each process runs inside a kill-on-close Job Object, so only processes it started
are listed or stopped. A heartbeat names the finished/total count and libtest's
long-running tests. The shard has an 18-minute budget, before the 20-minute step
timeout. A process with no test starting or finishing for 10 minutes is stopped.
In both cases the shard fails with a report instead of a bare `KeyboardInterrupt`.
These limits are bounds for diagnosis. Never raise them to make a hang pass.
The ACL timeouts were a PowerShell process per snapshot (#266). The
`repo::test_lane` and `repo::reflog` hangs stopped in the fixture's
`remove_dir_all` (run 43585251979, job 129866096548), with no child process
left: a deadlock between the test thread removing its repository and notify's
watcher thread. The `repo::stack`, palette and pull request comparison stalls
left no stage trace but follow the same steps. The tests dropped a live tab and
then removed the repository. Dropping the tab stopped its watcher, and
notify 8.2.1 closed the watched directory's handle while a successful
`ReadDirectoryChangesW` completion (caused by the removal itself) was still
queued. That completion re-armed the read on the closed handle value, which
`remove_dir_all` had just been given for its own synchronous directory handle.
The watcher thread then waited inside `ReadDirectoryChangesW` for a change in
that directory, and the test thread waited for the same file object in
`fill_dir_buff`. A stress probe's thread-stack dump showed exactly these two
frames (#211). notify 8.2.2 fixes it, and `Cargo.toml` now requires it. The
same probe showed that removing the repository under a tab dropped without
draining also failed with os error 32 in 273 of 1,440 tries, because the tab's
`git -C <repository>` was still running; those fixtures ignored the error. The
tests now close their tabs with `hang_diagnostics::live_tab`, which waits until
the tab's jobs are gone, before `hang_diagnostics::remove_fixture`, and the
historically hung ones run under `hang_diagnostics::bounded`. After draining,
an immediate removal still met os error 32 in 65 of 2,880 tries (with no `git`
of the tab left), which `remove_fixture`'s short retries absorb.
`repo::push::tests::toolbar_publish_starts_directly_with_one_remote_and_asks_with_two`
stalled once (run 43430908730) with no child process left in its Job Object. It
fits the watcher deadlock above (it closes a live tab and changes the
repository) but was not reproduced. The test now closes its first tab before it changes the
repository, as the app would, and traces its stages (`[hang-stage …]`), so a
repeat names the step it stopped in.

### Isolated and serial Windows tests

Every test runs in its shard's parallel libtest process, except those listed below, and
the Linux suite runs as one `cargo test` with no `--skip`: one process per test target.
`ci/test-shards.py` can run a test alone (`ISOLATED`) or a group one test at a time (`SERIAL_GROUPS`), each in its own
process of the shard, under the same watchdog. An entry needs a documented cause
that still holds, written next to it. It is never a substitute for a fix: once
the cause is fixed, the test goes back. `ci/test_shard_inventory.py` pins the
lists and checks that the partition stays complete and disjoint.

What remains (#211, unit 211-2):

- Serial on `repo-g-m`: `standalone::windows_metadata::native_equivalence_tests::`
  and `standalone::windows_metadata::native_refusal_tests::`. They compare the
  native policy protocol with the test-only PowerShell reference reader
  (`windows_metadata/script.rs`). Each reader run compiles its policy type with
  Add-Type under a 20-second child bound. The production helper that did the same until
  #266 exceeded that bound on loaded runners (run 44774004162), and in serial runs too
  (runs 48804612371 and 48828381395, [docs/ci-speed.md](ci-speed.md)). No file policy
  is read or written through PowerShell in production since #266.
- Nothing is isolated.

These went back into the parallel processes:

| Test (shard) | Added because | Cause and fix |
| --- | --- | --- |
| `repo::drag_drop::tests::a_commit_dropped_on_another_of_the_branch_is_squashed_into_it` (repo-d-f) | raced with concurrent fixtures (#159) | The test went on when the earlier rewrite's late receipt changed the status. Since af2f4f09 it waits for the operation, and it delivers such a late receipt itself. |
| `repo::file_comparison::tests::actual_lens_boundary_buttons_stage_and_unstage_the_displayed_snapshot` (repo-d-f) | its index transaction preserves Windows ACLs | One PowerShell process per policy snapshot; in-process since #266. |
| `standalone::` (serial) and `standalone::model::tests::binary_whole_side_choices_preserve_bytes_and_stale_inputs_refuse_save` | PowerShell helper deadlines | #266, as above. Only the reference-reader tests stay serial. |
| `repo::reflog::tests::closing_the_view_stops_its_scan`, `repo::reflog::tests::a_commit_lost_in_the_terminal_comes_back_as_a_branch` (repo-q-r), `repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back` (repo-s) | hung among parallel fixtures | The notify watcher deadlock in `remove_dir_all` (above). notify 8.2.2, and the tests drain their tabs (#296). |
| `repo::rehearse::tests::applying_does_it_for_real_and_it_can_be_undone` (repo-q-r), `repo::tests::the_command_line_opens_a_file_s_blame_at_a_line` (repo-rest) | hung among parallel fixtures, with no trace of where | The same steps as the hangs #296 fixed: drop a live tab, then remove the repository. notify 8.2.2, and both tests now drain their tab (`hang_diagnostics::live_tab`) before the removal. |
| `parallel_bisect::tests::finds_the_first_bad_commit_with_any_parallelism` | slow (42s alone) | No failure was recorded. A slow test needs no process of its own; Linux always ran it in the main suite. |
| `app::palette::tests::thousands_of_branches_open_and_filter_quickly` (also a Linux step) | a 20-second wall-clock budget | Replaced by counts of catalog builds and ranking passes (28c36923). The counts are taken again when a background read changes what the catalog is made from. |
| `parallel_bisect::tests::a_test_past_its_limit_is_stopped_and_skipped` (a Linux step) | quick steps could also pass the 3-second limit on a busy runner | Only the blocking step runs; every other answer comes from the cache (#282). Its limit is 12 seconds, so that it starts first on a busy runner too. |

If a returned test fails again, read its report and find the cause; do not
isolate it again on a guess.

### Windows stress lane

`.github/workflows/windows-stress.yml` repeats exact tests on a native Windows
runner to reproduce intermittent hangs. Nothing starts it automatically, and no
other workflow calls it, so it never gates `CI result` or a release and never
holds a merge queue. Its token is read-only.

Start it from the Actions tab (Windows stress › Run workflow) or with
`gh workflow run windows-stress.yml -R JKamsker/gitcraft --ref <branch> -f tests='<names>' -f repeat=50`.
GitHub offers a dispatch-only workflow once it is on the default branch; `--ref`
selects the branch whose code and tests run. Its inputs:

- `tests`: exact libtest names (`repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back`),
  separated by spaces or commas, at most 10. Each must name exactly one test of
  one test binary; a substring filter is rejected after the build.
- `repeat`: runs of each test, 1-200 (checked before the build).
- `runner`: `windows-latest`, `windows-2025` or `windows-2022`.

The job builds the test binaries with `ci/windows-test-build.py` and the settings
and dev cache of `windows-tests.yml`. `ci/stress.py` then runs each test as a fresh
process (`<binary> --nocapture <name> --exact`) under `ci/libtest_watchdog.py`,
one repetition of every test per round. A run gets 5 minutes; past that it is a
hang: the watchdog records the owned process tree and a thread-stack minidump and
stops it. A run that exits 0 without libtest reporting the test as passed
counts as crashed. Runs continue after failures and hangs. The lane has a 260-minute budget
and starts a run only if its whole deadline fits, so a run cut short by the budget
is never counted as a hang; runs that did not start are reported as not run. The
job fails when any run failed, hung or crashed, or when not every run started.

The `stress-report-<runner>-attempt-<n>` artifact holds `report.json` (every run's
watchdog record, plus `stress`: per-test passed/failed/hang/crashed/not-run counts,
passing durations, and every run's outcome and evidence; rewritten after every
run), `junit.xml`, `summary.md`
(also the job summary), each run's log under `logs/`, and a thread-stack minidump
for each hang (`NN-stacks.dmp`, numbered like the logs). Locally on Windows: `python ci/windows-test-build.py`,
then `python ci/stress.py --test <name> --repeat 20`.

### Windows build latency

Windows Clippy runs in parallel with the test build, and remains a mandatory
`CI result` dependency. The test build uses `CARGO_PROFILE_DEV_DEBUG=line-tables-only`:
assertions, overflow checks, test selection and optimization levels stay unchanged.
Function names and source lines remain available for backtraces and the watchdog's
owned-child minidumps; full type/local-variable debug information is omitted.
The build still uploads PDBs. `windows-build-timings` holds Cargo's per-target
compiler timings, including failed builds where Cargo produced a report.

The test and Clippy caches have separate versioned keys. Only dev push CI writes
them; PRs restore the dev cache without saving isolated PR caches. The new test
key avoids reusing the previous immutable cache which reported a hit yet rebuilt
dependencies. Incremental compilation remains disabled, as rust-toolchain already
configured it. A first run with the new key is a cold build.

The ten shards remain complete and disjoint. `repo-g-m` also runs the
`standalone::` tests and two slow core tests (`CORE_ON_REPO_G_M` in
`ci/test-shards.py`), which shifted about 136s from the longest core shard to
the lightest one without adding runners ([docs/ci-speed.md](ci-speed.md)). `repo-s`
runs the parked-merge tests (`resolver::park::`, `CORE_ON_REPO_S`) for the same reason
([measurements](ci-speed.md#core-shard-rebalanced-2027-01-01)). They all
run in their shard's parallel process, apart from the serial group described in
[Isolated and serial Windows tests](#isolated-and-serial-windows-tests).

No verification is deferred to nightly: both Ubuntu runners, the full Windows
suite, both packaging smoke platforms and the conditional forge matrix still run
before merge. The existing nightly runs the same full contract; release still
requires `CI result` for its exact commit. Docs-only changes also retain the full
suite (the `changes` job selects only the forge lane).

## Measuring reliability

`ci/ci_metrics.py` measures a window of merges into `dev` (by default the last
20; `--since`/`--until` for a date range) from the GitHub API through `gh api`:
first-attempt pass rate of PR and `dev` push CI runs, re-runs, cancelled ratio,
same-SHA flaky jobs (failed and passed on the same SHA), time to the first
actionable failure, post-merge Release reds, per-job duration drift and the last
known-green `dev` SHA. It prints Markdown, and `--json` writes the metrics.

```sh
python3 ci/ci_metrics.py                       # the last 20 merges into dev
python3 ci/ci_metrics.py --logs                # + failing test names of flaky jobs
python3 ci/ci_metrics.py --record window.json  # keep the API data
python3 ci/ci_metrics.py --replay window.json  # recompute offline
```

It reads lists with `per_page=100`, one jobs listing per finished run (none for a
run cancelled on its first attempt), earlier attempts only for re-run runs, and job
logs only with `--logs`, only for flaky jobs. `--max-calls` bounds the calls
(default 1500); it stops when fewer than 200 remain in the rate limit.
