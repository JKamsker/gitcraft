# Issues #178 and #198: the finished state

Measured at `3f7d33bd` (`dev`). "Before" is `760c79bb`, the last commit before the first phase
of #178, unless a row names another one. Each child issue has its own evidence; this page
links it and adds what covers the whole.

## What is and isn't shown

The code changes that #178 and #198 ask for are on `dev`, with the limits that the tables below
name. In short:

- Every Rust file is within 500 lines, and CI refuses one that isn't. At `a4d84171`, 355 weren't.
- Features change each other's tab state in 83 places (feature and field) instead of 251, and a
  gate refuses new ones. `RepoTab` itself didn't get smaller: it has 242 fields, against 188 before the
  first phase and 245 before #200.
- Steps of an operation are typed, saved timelines still read, and requests that get lost or
  come late are answered.
- It isn't faster. In the median, the 118 speed cases take 7.5% longer than before the first phase, and
  opening many tabs at once takes about twice as long. The [speed section](#speed) says where the
  time goes. The two versions are seven weeks of new features apart, so the numbers compare the two
  states of the app and not the refactoring alone.

## Central state

| Measure | `760c79bb` | `a4d84171` (before #200) | `3f7d33bd` |
| --- | ---: | ---: | ---: |
| `RepoTab` fields | 188 | 245 | 242 |
| Constructor lines | 208 | 266 | 257 |
| Dispatcher lines | 422 | 631 | 332 |
| Root `Action` variants | 165 | 222 | 174 |
| Cross-feature mutations, (domain, field) pairs | not measured | not measured | 83 |
| Production functions over 100 lines | 94 of 7,416 | 381 of 11,703 | 395 of 14,512 |
| Largest production function, lines | 620 | 863 | 461 |

The gate that counts cross-feature mutations came later. It found 251 before
#194's first step, 208 at `2990cf6b` and 83 now.

[Architecture](../architecture.md#change-amplification) has the history: how many commits touched
a central declaration, how many files a change to one feature touches, and what each number
leaves out. By window of 69 commits, oldest first, 70%, 29% and 22% of the commits touched one of
the four declarations. Of the 21 merges since `2990cf6b`, eight did: four belong to #193, #194
and #195, and four are large features of #173 that added tab state or an action. So a feature
that needs a new field on the tab still edits the struct and the constructor. One that extends an existing
owner doesn't, as the worked example shows.

Long functions didn't go away. The number over 100 lines rose before #200 and has been flat since;
the gates limit the file and the branching of a function, not its length.

## File size (#198)

| | `760c79bb` | `a4d84171` (before #200) | `3f7d33bd` |
| --- | ---: | ---: | ---: |
| Tracked `.rs` files | 954 | 1,456 | 3,320 |
| Physical lines | 309,476 | 561,393 | 703,767 |
| Over 500 lines | 159 | 355 | 0 |
| 300 to 500 lines (a warning) | 277 | 409 | 862 |
| Largest file | 2,203 | 3,623 | 500 |

Counted over the tree of each commit, comments and blank lines included. For `3f7d33bd` that is
`python3 ci/rust_file_size.py --revision 3f7d33bd`: 3,320 files checked, 862 warnings, 0 errors. More files
are in the warning range than before because the ones that were over the limit became several.

## Speed

Release builds of both commits on Linux x86-64, in a shared container with 4 cores and 15 GB, with the
same inputs. Another run on this machine differs by about a fifth, so differences under 20% say little.

`ci/bench-cpu.py`, 118 cases, four runs of each version in turn. The table has the medians of
the elapsed time.

| Case | `760c79bb` | `3f7d33bd` |
| --- | ---: | ---: |
| Median of all cases | | +7.5% |
| `repository/operation-state` | 4.3 ms | 0.02 ms |
| `history/commit-detail` | 244 ms | 83 ms |
| `repository/status-clean-400-files` | 58 ms | 42 ms |
| `repository/reload-metadata` | 52 ms | 62 ms |
| `ui/graph-warm-frame` | 3.7 ms | 4.6 ms |
| `ui/sidebar-frame` | 0.37 ms | 0.49 ms |
| `documents/*`, `diff/open/*` (range) | 216–379 ms | 473–656 ms |
| `operations/checkout-cycle` | 9.4 ms | 47 ms |
| `operations/commit-reset-cycle` | 10 ms | 46 ms |
| `transport/fetch-up-to-date-local` | 8.8 ms | 23 ms |
| `ui/palette-items` | 0.02 ms | 8.9 ms |

- **A command that writes takes about 20 ms longer**, and a cycle above runs two or three. The app
  looks for the end of a command every 20 ms. #324 notices the end of a read at once; for the others
  the tick stays on purpose, because stopping what a finished command left running any sooner would cut
  off a hook's background job.
- **The palette** builds its labels from the translations when it opens, once each time.
- **Opening a document or a file's diff** takes about 1.3 to 2.2 times as long. What each part of that costs wasn't
  taken apart.

`ci/bench-processes.py`, three runs each, medians. Every tab shows the same repository.

| | `760c79bb` | `3f7d33bd` |
| --- | ---: | ---: |
| 1 command | 109 ms | 127 ms |
| 10 commands at once | 222 ms | 144 ms |
| 50 commands at once | 964 ms | 636 ms |
| 1 tab loading | 345 ms | 343 ms |
| 10 tabs at once | 1.9 s | 3.5 s |
| 50 tabs at once | 8.7 s | 19.2 s |
| Git commands for 50 tabs | 1,032 | 1,915 |
| CPU time of the app for 50 tabs | 3.2 s | 16.4 s |
| Peak memory with 50 tabs | 188 MB | 265 MB |
| Longest pause of the main loop, 50 tabs | 30 ms | 43 ms |

A tab reads nearly twice as much as it did, which explains most of the longer loading. The CPU time
has two more causes, seen in the time per thread. The folder watcher's threads take the largest part, and
their cost per tab grows with the number of tabs (74 ms each with 5 tabs, 160 ms with 40), probably because each tab
on the same repository is told of what every other one reads. And the main loop compares the
connection settings several times whenever it looks after a tab: with 20 tabs it used 1.2 s against 0.1 s.
The app doesn't open 50 tabs at once by itself: tabs that aren't shown load when they are.

Writing 20,000 files into a watched folder costs the watcher 0.32–0.38 s of CPU, against 0.27–0.30 s.

## Coverage and tests

| | `760c79bb` | `a4d84171` (before #200) | `3f7d33bd` |
| --- | ---: | ---: | ---: |
| Test functions in the tree | 3,362 | 5,128 | 6,833 |

Every job of CI passed at `3f7d33bd`: the tests on two Ubuntu versions and Windows, the recording of crash
recovery on both systems, lint, and the packages. The forge jobs didn't run
for that commit, because it changes no forge code; they passed in the nightly run on `ee731202`, two merges earlier.

Line coverage on Linux at `3f7d33bd`, with the default features: all workspace targets, and then the workloads of
`ci/bench-cpu.py` once, as `ci/coverage.py --workflows` does.

| Code | Lines measured | Covered |
| --- | ---: | ---: |
| Production | 291,711 | 76.4% |
| Test files and test items in production files | 46,651 | 92.5% |

- The summary of `cargo-llvm-cov` mixes the two and gives 78.1% (280,348 of 358,912). It counts more lines than its
  line-by-line export has, which the table uses. Tests and production are told apart with `ci/rust_modules.py`, as for the
  function lengths.
- The largest gap is code that draws. Files named after a view, panel, page, dialog and the like are 24% of the
  production lines, are covered to 63%, and hold 38% of the lines not covered. The rest is covered to 81%. In 37 files of 50 or
  more measured lines nothing runs, among them the line dossier's view, the reflog's view and the panel for LFS locks.
- Code that only Windows or macOS compiles isn't in these numbers, and tests that need SSH, WSL or a real forge
  return early or are left out.
- In that run 6,586 library tests passed, 19 failed and 38 were left out. The 19 failed on this machine without the
  coverage too: `git` is a wrapper script and a newer version here. They pass in CI.
- The [earlier number](../cpu-workflows.md), 73.26%, is from macOS on an older commit and includes the bodies of the tests, so
  the two can't be compared.

## The Linux timeline test of release run 42424817219

The failure was a real loss of data, not timing in the test. A timeline write ran in the
tab's own scope, so closing the tab dropped a write that was still queued. A tab opened again
read the older file, took the last operation for a change made elsewhere, and undoing the
next one restored the wrong branch. Putting the older file back between closing and opening
gives the assertion of the run (`left: "main"`, `right: "fëature/ünï"`). #305 lets the write
outlive its tab, has a new tab wait for it, and writes what is left as the window closes.
`closing_a_tab_does_not_drop_its_queued_write` fails with the write back in the tab's scope.
No retry or longer limit was added.

## #178, item by item

"Done" means the code and its tests are on `dev`; "accepted" means the item is met with a
limit that is named.

| Item | State | Evidence |
| --- | --- | --- |
| **1** Script for size, length, complexity, churn | done | `ci/architecture.py`, `ci/clippy_packages.py`; what each number doesn't prove is in [Architecture](../architecture.md#reproduce-the-survey) |
| **1** Inventory of fields, actions, producers, requests, undo formats | done | [Owners and lifetimes](../architecture.md#owners-and-lifetimes), [sentinel inventory](../architecture.md#operation-sentinel-inventory) (checked against the source by `sentinel_inventory_tests.rs`), [async request ownership](../async-requests.md) |
| **1** Test and coverage inventory | done | [Coverage and tests](#coverage-and-tests) |
| **1** Speed and resource baselines | accepted | [Speed](#speed): Linux only. SSH and WSL not measured |
| **2** Coherent owners, fields moved with their operations | done | [#194's evidence](architecture-194.md): commit editor, reword, PR list, drafts and focus, diff, terminals, issue work, with their load, close, suspend and late-answer tests |
| **2** `RepoTab` as a thin boundary | accepted | Direct writes across features went from 251 (domain, field) pairs to 83, and the fitness gate refuses new ones. `RepoTab` still has 242 fields and remains the coordinator |
| **2** Types against invalid transitions; persisted data kept | done | `CentralPage`, private owner fields, `Plan`; the saved timeline format is unchanged |
| **2** One feature end to end first | done | #179, terminals: [evidence](architecture-178.md) |
| **3** `OperationStep` and `OperationPlan` with explicit variants | done | #193 (closed): `src/repo/operation_plan/model.rs`, every producer builds typed steps (#294, #297, #299, #300, #319) |
| **3** Strings only at the command line boundary | done | Only the typed model reads and writes the markers; `sentinel_use_tests.rs` fails on another use |
| **3** Validation and order explicit; cancel, offline, retry, undo, leases | done | `real_git_tests.rs` (`a_cancel_between_steps_runs_no_queued_one`, `a_sign_in_retry_goes_on_at_the_step_that_failed`, `a_plan_refuses_once_what_it_was_built_on_moved`), `forks/tests/recovery_leases.rs` |
| **3** Saved timelines stay readable | done | `legacy_fixture_tests.rs`: `canonical_fixtures_round_trip_byte_for_byte`, `records_missing_later_fields_decode_with_defaults_and_round_trip_semantically` |
| **3** Round-trip and adversarial tests | done | `model_parity_tests.rs`, `model_encode_coverage_tests.rs`, `push_dispatch_tests.rs`, and `a_check_in_a_linked_worktree_asks_that_worktree` |
| **4** Handlers with their features | accepted | One route per feature in the dispatcher (631 lines before #200, 332 now); six action families moved with #194 |
| **4** Palette entries near their features, in a fixed order | done | #292 and #305; `palette_snapshot.txt` pins every entry and its order |
| **4** Settings pages apart | done | `page_ui` is 31 lines; one file per page in `src/settings` |
| **4** No registry, no string lookups | done | Contributors are composed in code, one line each |
| **5** Audit of request lifetimes | done | [Async request ownership](../async-requests.md): a table per flow and eleven gaps, all fixed |
| **5** Shared typed utilities where useful | done | `spawn_or`, `then`, `forge_then`: they don't compile for a result that can't say it was lost (#314) |
| **5** Close, suspend, resume, switch, overlap, retry, late answers | done | The [test list](../async-requests.md#existing-coverage), with `race_tests.rs`, `refresh_stress.rs` and `lost_jobs.rs` |
| **6** Cross-feature tests on real Git and the headless window | done | `race_tests.rs`, `worktree_switch_reads.rs`, `commit_changes/selection_tests.rs`, `pr_view::stale_tests`, `ci_view::stale_tests`, `timeline/tests/tab_persistence.rs` (`operations_are_kept_across_a_restart_and_undo_still_works`), `https_recovery.rs` |
| **6** Flaky tests, the timeline test of run 42424817219 | done | [A real loss of data](#the-linux-timeline-test-of-release-run-42424817219), fixed in #305. The other causes found are in #211's records |
| **6** Lint and tests on every PR; forges; macOS | accepted | Linux and Windows on every PR; Forgejo and Gitea nightly and when forge code changes; macOS stays off because its runners don't pick up jobs |
| **6** Snapshots and exact commands | done | `palette_snapshot.txt`, `branch_actions_argv_tests.rs`, `partial_patch_argv_tests.rs`, `working_tree_edits_argv_tests.rs`, `timeline/plans_argv_tests.rs` |
| **7** Trends for central touches, coupling, functions, files per change | done | [Central state](#central-state), and [Architecture](../architecture.md#change-amplification) |
| **7** Convention for new features | done | [Architecture](../architecture.md#convention-for-new-feature-work) |
| **7** Static checks with a ratchet | done | [Architecture boundaries](../architecture-boundaries.md) (#209): forbidden dependencies, field access and symbol budgets |
| **7** A real change without central edits | done | [Pinned commit ranges in a task context](../architecture.md#a-behavior-added-without-a-central-edit) |

## #198, item by item

| Item | State | Evidence |
| --- | --- | --- |
| **1** Instruction in `AGENTS.md`, other guides in line | done | Its section "Rust source size and maintainability"; there is no nested `AGENTS.md`; [Architecture](../architecture.md#mandatory-rust-file-size-policy) and [Development](../development.md#rust-source-size) say the same |
| **2** Checker for every tracked `.rs` file, one source of truth | done | `ci/rust_file_size.py`: no exemptions, `--staged` and `--revision` |
| **2** Tests at 299, 300, 499, 500 and 501 lines, line endings, names, staged contents | done | `ci/test_rust_file_size.py` |
| **2** CI fails above 500 | done | `rust-file-size.yml` runs before every other job of CI, and in the release |
| **2** Optional local hook | not supplied | The issue leaves it optional; `ci/check.py` runs the same checker before a push |
| **3** One grammar for Git's global options | done | `src/git/global_options.rs`, used by all four callers; `separate_and_attached_values_cannot_become_subcommands`, `incomplete_unknown_and_internal_steps_are_not_guessed` |
| **3** Typed operations | done | See #178 item 3 |
| **3** Feature ownership and async lifetimes | done | See #178 items 2 and 5 |
| **3** Parking as recoverable, journaled steps | done | `src/resolver/park/journal`, [durability audit](../../src/resolver/park/DURABILITY-AUDIT.md) (#205) |
| **3** Failure injected at every transition, exact bytes kept | done | 47 boundaries killed and restarted in CI on Linux and Windows; simulated power cuts on ext4, xfs and btrfs |
| **3** Diff selection with one owner and explicit row mapping | done | `src/repo/diff`; #197 closed, #196's behavior kept by its tests |
| **3** Settings renderers per page | done | `src/settings/*_page.rs`, `persistence_tests.rs`, `defaults_tests.rs` |
| **3** Push preflight in parts | done | `src/push_preflight`: capture, parsing, routing, objects, findings, scan. `scan` went from 705 lines to 124 |
| **3** Causes behind the serial Windows tests | done | #190 (closed), #310; what is left to watch is in #211 |
| **Done** Full inventory with no file over 500 | done | [File size](#file-size-198) |
| **Done** Compatibility, and Linux, Windows, SSH, forge paths | accepted | CI has a real OpenSSH server and the forges; WSL is not covered |
| **Done** Measurements bound to a commit | done | This page |

## Not tested, or open

- **WSL** isn't covered by CI, and its speed and that of **SSH** weren't measured. The SSH
  behavior is tested against a real OpenSSH server.
- **Windows and macOS**: Windows runs the tests on every pull request; its speed and coverage weren't
  measured. macOS runs in neither.
- **A native window with a GPU** wasn't measured. The frame times above are the headless window's.
- **Power loss** was simulated on ext4, xfs and btrfs, not tried on hardware. What that doesn't show is in the
  [durability audit](../../src/resolver/park/DURABILITY-AUDIT.md) (#205, closed).
- **#194** stays open for a decision: 83 cross-feature mutations are left.
- **#211** stays open to watch the CI for flaky runs.
- **The speed costs above** (writes, documents, many tabs on one repository) are known and not fixed here.
