# PR 200: unresolved native Windows test hangs

## Evidence and scope

Run 42937657050, jobs 130261272087 (`repo-g-m`) and 130261272011
(`repo-rest`), used merge candidate 163627b22e2010d8112e98a3520d138eb78e7946.
Both shard steps reached their existing 20-minute timeout. Aggregate job
130268961293 failed downstream; it does not establish a separate test defect.

The graph matrix test
`repo::graph_view::layout_tests::all_bars_sequential_pointer_exchanges_preserve_siblings_and_origin_after_auto_fit`
reported running over 60 seconds at 01:42:12 UTC, then **passed** at
01:44:14 UTC. That warning alone is a negative control against identifying every
60-second warning as a permanent hang. The palette and PR comparison tests
reported over 60 seconds at 01:43:21 and 01:42:41 respectively, with no completion
before cancellation at 02:00:33. These logs contain no stack or last-stage trace
establishing where those tests stopped.

## Source investigation

The palette fixture creates seven commits through `git::fixture::Repo`, opens a
live `RepoTab` (including a background filesystem watcher), and polls for settled
history. The PR fixture creates four commits, opens a live tab, and polls for the
failed comparison and successful comparison's seen receipt. Both eventually
drop a live tab and remove their repository. Their wait loops bound iterations
or elapsed wall time, but **a synchronous poll, Git call, or destructor can block
inside that bound**. This is a hypothesis to distinguish, not a demonstrated
cause. The graph fixture constructs deferred tabs without opening a live watcher
and exercises 48 cases and six dividers per case.

The palette's fixture/open/settle code already appears in `760c79bb`; versions
fixture history includes `9da1c058`, `105033ac`, and `cea7dfb5`. The issue 198
extraction in `9e145dab` moved polling/submission into core seams. Inspection
included the task pool queue lock and cancellation paths, command-source and
command-cache mutexes, synchronous local Git dispatch, and watcher construction
and teardown. No evidence links a particular lock or process ownership failure
to these two Windows hangs. Recovery changes under separate review are outside
this diagnostic slice.

## Diagnostic behavior

Only these three tests opt into `repo::hang_diagnostics`. Their stderr contains
`[hang-stage TEST] begin LABEL` and `end LABEL (ELAPSED)` pairs; `unwind` denotes
panic unwinding, and `end` denotes return, not assertion success. A final unmatched
`begin` identifies the outstanding scope. Nested scopes report fixture Git calls
on the test thread, each poll with its input state, assertions/comparison stages,
and explicit teardown in the original drop order. Matrix scopes identify width,
auto-fit, scale, offset, divider, and harness construction/destruction.

The trace is thread-local: background worker Git calls are not traced or claimed
to be traced. A poll stall with no nested Git entry still needs a native stack or
more focused instrumentation; a completed poll with loading state remaining
needs worker/scheduler evidence. This is deliberately test-only diagnostics,
not a functional fix, timeout adjustment, retry, coverage reduction, or new
isolated shard. Tests and runtime assertions retain their existing coverage.
No native Windows execution is available locally; Linux passes cannot establish
resolution of a Windows hang. Parent validation and independent review remain
required before publishing a final candidate.

## Lane follow-up (#211): blocking calls and owned lifetimes

The `dev` run 43704238820 (job 132790729702, d24ac13d) and PR #238
run 43671605139 (job 132689023607) stalled in the lane tests. The former
finished 185/186 tests and stopped at 676 seconds. The reported Job Object
contained only the Rust executable; this does not identify the blocking Rust
frame or prove a root cause. Prompt/editor and pipe-holder explanations lack
support in these snapshots.

The live lane tests now seed `show_test_lane` through `put_for_test`, avoiding
`Settings::set` and its process-wide profile application. Their bodies run under
an immutable default connection context inherited by background work. The rebase
test explicitly drops its first live tab before rebasing and reopening.

Eight live lane tests, the Git lane rebase test, the stack conflict-resume/abort
test and the ghost rebase-key test supervise their entire owned body with a
90-second `recv_timeout`. This includes fixture setup, synchronous Git, blocking
polls, assertions and teardown; the inner elapsed-time loops alone cannot bound
these calls. A worker panic is propagated to libtest. A timed-out worker is never
joined, since that could hang again; CI's existing owned-process watchdog is
responsible for terminating it and its descendants. Local libtest fails without
waiting for that worker, and process exit ends it. No production timeout changes.

Read `[hang-stage TEST] begin/end/unwind LABEL` in the uploaded per-process log.
The last unmatched begin locates a fixture Git operation, opening/settling poll,
start, rebase, reopen, assertions/actions or cleanup. `[hang-deadline TEST]`
prints the active scope chain independently of the blocked worker. Existing
`GITCRAFT_TEST_PROCESS_TRACE=1` remains enabled for all Windows shards: correlate
its process launch/completion entries with the stage, rather than assuming that
a missing Git child establishes which Rust lock is blocked.

On Windows Actions, the deadline reporter leaves a 15-second diagnostic window.
The watchdog recognizes the deadline marker immediately, saves a bounded
10-second `MiniDumpNormal` attempt of its still-owned direct child, records the
Job Object snapshot, then terminates only its owned process tree. The same dump
attempt runs on ordinary shard/stall expiry. `report.json` records `thread_dump`
status/path/error; `NN-stacks.dmp` is uploaded alongside logs and JSON/JUnit by the
existing always-upload step. Open the dump with WinDbg and run `~* kb` to inspect
all thread stacks (matching executable/PDB symbols improve frame names). These
stack dumps can contain stack memory; treat them as diagnostic artifacts. Dump
failure is recorded and never converts a timeout to success. No extra GitHub CI
retry or longer test budget is introduced. Native Windows resolution remains
unproven until these diagnostics and repeated Windows runs establish it.

## File-comparison staging timeouts (#211)

dev run 44774004162 (repo-d-f, attempt 1) failed three staging tests with
`process timed out and was stopped. Recovery: ...gitcraft-index-recovery-1388-{0,1,2}`
at +127.9s, +148.1s and +168.2s: exactly 20 seconds apart. PR run 44763643286
(git-a-m) failed `guarded_patch_...` the same way. The recovery path places each
error inside `index_transaction::apply`, after the index lock was taken.

That transaction took about nineteen Windows access-policy snapshots plus one policy
copy, each a PowerShell process compiling the policy type with Add-Type under a
20-second bound. In tests these helpers are serialized process-wide
(`windows_metadata/fixture_resources.rs`), so when one helper overran its bound the
next one started only then, and overran 20 seconds later: the observed spacing.
Locally (32 threads, unloaded) one staging test started 38 helpers (0.3-0.7s each,
24s for the test); three parallel file_comparison runs started 759 helpers, waited
up to 11.5s for the helper lock and kept every staging test over 60 seconds.

`gitcraft_os::windows_policy` now runs the protocol in-process, with two deliberate
improvements over the helper. Every call goes through one handle opened with
`FILE_FLAG_OPEN_REPARSE_POINT`, and a name-surrogate reparse point (symbolic link, junction,
WSL link) is refused, while Cloud Files placeholders, Dedup and other non-surrogate reparse
points are the file itself (`FileAttributeTagInfo`); only the final component is no-follow;
named streams are listed through the same handle (`FileStreamInfo`). When the token holds SeSecurityPrivilege it is enabled for the call on an
impersonated duplicate of the process token, so elevated users still capture the audit SACL. Without
the privilege the scope narrows to OWNER|GROUP|DACL|LABEL before OWNER|GROUP|DACL,
so a low-integrity label is captured and copied instead of dropped. The descriptor is
canonical and bound to the scope captured; copies set explicit DACL protection, SACL
protection only with the SACL, and are verified on target and source in that scope.
No PowerShell process is started for access metadata outside tests. The calls are
synchronous file-system calls without a process deadline; every caller runs on a
background worker (staging via `spawn_mutation`, standalone via `standalone::submit`)
and inherits the OS I/O timeouts. The helper remains the reference: the native tests
check byte-identical snapshots within the helper's scope for inherited, granted, denied,
labelled and protected (under a widening parent) files, equal copies, a kept label, and
refusal of named streams and junctions. File symbolic links are checked only where they
can be created unprivileged; FAT/exFAT volumes need administrator rights to mount and are
not covered. The 20-second bounds are unchanged.
## Root cause (#211, unit 211-4)

Isolated stress runs on `dev` d9db287f (runs 48863685143 and 48863689390) passed
every test 50 of 50 times. A probe that drops a live tab and removes its
repository, four at a time (run 48874739480), hung once in 12 runs. Its
thread-stack dump, symbolized with the run's PDB, shows the removing thread in
`std::fs::remove_dir_all` → `fill_dir_buff` and the `notify-rs windows loop`
thread inside `ReadDirectoryChangesW`, called from `handle_event` re-arming a
stopped watch. notify 8.2.1 closed the watched directory's handle before a
queued successful completion ran; that completion re-armed the read on the
reused handle value, now `remove_dir_all`'s synchronous directory handle, and
each thread waited for the other. notify 8.2.2 waits for the completion before
closing the handle; `Cargo.toml` requires it. The probe also showed that a
removal under a tab dropped without draining failed with os error 32 in 273 of
1,440 tries (its `git -C` still running). See `docs/ci.md` (Windows hang
diagnostics) for the test changes.

## Isolation removed (#211, unit 211-2)

With the ACL helper gone from production (#266) and the watcher deadlock fixed
(#296), `ci/test-shards.py` no longer runs any of these tests in a process of
its own: the reflog, stack, rehearsal, CLI blame, drag-and-drop squash and
staging-lens tests, the `standalone::` group, and the palette and parallel
bisect tests. The rehearsal and CLI blame tests now also drain their tabs
before removing the repository. Only the tests that start the test-only
PowerShell reference reader stay serial. See `docs/ci.md` (Isolated and serial
Windows tests) for each test's cause and fix.
