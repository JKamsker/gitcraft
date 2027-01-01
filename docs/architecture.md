# Architecture and change amplification

Issue [#178](https://github.com/JKamsker/gitcraft/issues/178) is an incremental
refactoring program. PR #179 established this survey and terminal ownership;
PR #200 delivered the principal hotspot decompositions, typed plan boundaries,
private feature owners and scoped requests. #193, #194, #195 and #205 carried
that on and tested it. [The finished state](validation/architecture-178-final.md) has the evidence
for each item of #178 and #198, the measurements, and what is not covered. The
historical inventory below is a baseline, not an instruction to redo shipped work.

Dependency direction, feature ownership and `RepoTab` field access are enforced separately
by the [architecture fitness gate](architecture-boundaries.md) (#209); the lexical survey
below remains advisory.

## Mandatory Rust file-size policy

Try to keep each Rust file below **300 physical lines**. Files at **300–500**
lines produce actionable warnings; **500 passes and 501 fails**. Every tracked
`.rs` file anywhere in the repository is covered, including tests, examples,
build scripts, and committed generated/vendor files. Comments and blanks count.
There are no exemptions, baselines, suppressions, or warning-only hard-limit modes.

Use `python3 ci/rust_file_size.py` before committing. See the
[contributor instructions](development.md#rust-source-size) for staged and
immutable candidate checks and the exact counting convention. CI and release
validation run that same checker against the complete candidate tree.
Decompose along ownership boundaries; minification, arbitrary splits, giant inline
expressions, partial types solely for line counts, and moving the same oversized
responsibility into another hierarchy level do not satisfy the policy.

PR #200 brought every file under the limit, and none is over it at `3f7d33bd`. The ownership and safety work of
[#198](https://github.com/JKamsker/gitcraft/issues/198) that belongs to it is listed with its evidence in
[the finished state](validation/architecture-178-final.md#198-item-by-item).

## Reproduce the survey

### Enforced compiler complexity budget

`python ci/clippy_packages.py` runs locked, strict all-target Clippy for every
tracked Cargo package, selecting each manifest and package explicitly. It enforces
`clippy::cognitive_complexity` with a threshold of **25**, configured in the
repository's single `clippy.toml` and forbidden in every package manifest.
Independent workspaces and nondefault members cannot escape the compiler gate;
the recovery harness uses its explicit `recovery_recording` profile. PR lint,
Windows validation, and release builds run it. This is Clippy's branching score, not a
measurement of human comprehension. It is separate from the advisory lexical
survey below and the unconditional full-tree 500-line cap above.

Clippy analyzes the code compiled for that platform/features; inactive cfg
branches and macro-generated bodies are not a complete source inventory.
Use all-target builds on supported platforms and preserve behavioral tests.
`ci/complexity_policy.py` checks all tracked Rust sources and Cargo/Clippy
configuration, including inactive branches, to reject per-item threshold
overrides, nested configurations and packages missing the forbidden lint.
Local `allow` attributes cannot override `forbid`. Do not move complex behavior
into macros to avoid analysis or split functions without clear responsibilities.

With Python 3.11+, check working contents, the complete index, or an immutable
candidate using `python3 ci/complexity_policy.py`, `--staged`, or
`--revision HEAD`. The shared CI gate runs policy checks and dependency-free
compiler fixtures: score 25 passes, score 26 fails, including closures, async
bodies and nested functions. Run those with:

```sh
python3 -m unittest discover -s ci -p 'test_complexity*.py' -v
```

### Advisory history and lexical measurements

From the repository root, with Python 3.10+ and Git:

```sh
python3 -m unittest discover -s ci -p test_architecture.py
python3 ci/architecture.py --revision 760c79bb69ffc3af5401612bd9c48dcd254eca54 \
  --commits 207 --output /tmp/architecture-before.json
REV=$(git rev-parse HEAD)
cargo run --locked --release --manifest-path ci/arch-fitness/Cargo.toml -- \
  report --revision "$REV" --json /tmp/fitness.json
python3 ci/architecture.py --revision "$REV" --commits 207 \
  --fitness-report /tmp/fitness.json --output /tmp/architecture-after.json \
  --results docs/architecture-results.json --compare docs/architecture-results.json
```

The history needs the full first-parent window: in a shallow clone that cuts it off the
script stops; run `git fetch --unshallow` first. `--results` writes the compact
[results](architecture-results.json); `--compare` takes an earlier full report or
results file (including the schema-1 results' `after`), prints each metric's
`before`, `after` and `delta`, and records them in the results as `compare`. It
reads the earlier file first, so both options can name the same file. Metrics an
earlier file lacks have a `null` delta.

The full [baseline](architecture-baseline.json) binds the source and Git history
to a commit and tree. Running at that revision reproduces the JSON, with no
timestamps or machine paths, except that the current script (schema 3) adds the
`central_declarations`, `change_amplification` and `fitness` sections to it, and
`feature_isolation` and `function_trend` when `--policy` is passed, and counts 27 more
functions: those with an array type in the signature, or after a comment ending in a quote,
were missed. It includes all tracked Rust under `src/` and
`crates/`: tests, generated-looking source and all conditional branches included.
Sources are raw blobs, so export attributes and uncommitted edits do not change
them; symlinks are excluded. Physical LOC includes comments/blank lines. Function length spans `fn` through
its closing brace. Large-function/struct lists are size rankings, not findings.

The scanner masks comments (including nested block comments), strings/raw strings
and character literals before matching declarations. It is a lexical survey,
**not a Rust parser**: macro token trees, unusual signatures containing const
blocks and multiple fields on one line can distort counts. `branch_tokens`
counts `if`, `for`, `while`, `loop`, `match`, `&&`, `||` and `?` in each body;
it is neither cyclomatic nor cognitive complexity (match arms aren't counted,
nested functions/macros are not semantically resolved). Validate suspicious
results in source. These lexical complexity scores remain advisory. The separate
mandatory full-tree physical file-size gate above supersedes the earlier guidance
rejecting a blanket LOC gate (#198).

History uses the most recent 207 first-parent commits reachable from the selected
revision, including merge deltas against the first parent. Each text file gets a
commit frequency and added/deleted line count. Rename detection is explicitly
disabled; Myers diff, no external diff/textconv and quoted paths are pinned so
ordinary local diff settings do not change the results. Repository attributes
and Git's version can still affect text/binary classification and diff results;
keep those comparable for historical trends. This window differs from a fixed
calendar range, can include older commits, and does not follow renames. A large
move inflates churn. Frequency and churn indicate investigation targets; they do
not establish bugs, ownership or feature boundaries. Median text files changed
per commit includes integrations/docs/refactors; it is **not** the median for
isolated feature changes, which [`feature_isolation`](#isolated-feature-changes)
measures. Compare equal windows when tracking trends.

At `760c79bb`: 948 Rust files, 308,298 physical lines, 188 `RepoTab` fields,
208 constructor lines, 422 dispatcher lines and 165 root action variants.
`repo/mod.rs`, `actions.rs` and `apply.rs` occur in 108, 71 and 66 commits of
this window. These replace the issue's older source baseline, not its historical
Oct 27–Nov 8 analysis. Measure central state/constructor/dispatcher edits in each
new isolated feature PR as well as file sizes.

### Change amplification

File churn cannot follow `RepoTab` since PR #200 moved its struct to
`src/repo/tab_owner/model.rs` and its constructor to `construction.rs`: from then
on, `repo/mod.rs` churn no longer measures it. The survey therefore finds the
four central declarations of #178 by name, not by path: the `RepoTab` struct
(its fields), `new_deferred` and `apply` declared directly in an inherent
`impl RepoTab` block (constructor and dispatcher), and the root `Action` enum, the
`enum Action` nearest to `RepoTab` in the directory tree (the tray's and Git
backend's `Action` enums are farther away). A missing or ambiguous declaration
fails the run. `central_declarations` records where each is.

`change_amplification` follows each declaration backwards through the surveyed
first-parent commits. A commit touches it when a changed line of its first-parent
diff (`-U0`, the same pinned diff options, no rename detection) lies within the
declaration's span before or after the commit; changes elsewhere in the same file
do not count. When the declaration is not in the same file before the commit, it
moved: the changed file nearest to it that lost such a declaration in the commit
is followed (a move touches the declaration on both sides). Equally near sources
fail the run. With no source, the commit created it and earlier commits do not
count. `locations` lists the files each one
lived in, newest first, and the results' `history_window.central_files` gives
their churn. `overall` counts the commits touching each declaration and `any` of
them, with their share of the window; `windows` splits the survey into equal
consecutive windows (`--windows`, default 3; the oldest remainder is dropped),
newest first. Compare shares only across equal window sizes. A touch says a
commit edited a central declaration, not that it had to: refactors, renames and
moves count like feature work. Doc comments and attributes above a declaration
are outside its span. `touching_commits` in the full report lists each commit's
touches for audit. On `dev`, these counts agree commit for commit with
`git log -L` over the same declaration ranges, followed across the move by hand.

`fitness` reports the [architecture fitness gate](architecture-boundaries.md)'s
cross-feature `RepoTab` mutations: `baseline_cross_feature_mutations` is the
number of (domain, field) pairs its committed `ci/arch-fitness/baseline.json`
allows at the revision. With `--fitness-report` (the gate's `report --json` for
the same revision; another revision is refused) it adds the measured pairs, their
mutation sites, the number of mutating domains and the gate's `RepoTab` field
count. These are resolved by the gate's parser, not by this lexical survey.

The [results](architecture-results.json) at `3f7d33bd`, over 207 commits back to
`dd191da0`: 242 `RepoTab` fields, 257 constructor lines, 332 dispatcher lines and
174 root action variants. 83 commits (40%) touched a central declaration: fields
67, constructor 66, `Action` 56, dispatcher 63. By window, oldest first, the
share touching any of them was 70%, 29% and 22%. The last one was 14% at `2990cf6b`:
of the 21 merges since, eight touched one. Four of those finish #178's own work
(#193, #194, #195), and four are large features of #173 that added tab state or an
action of their own. The gate measures 83 cross-feature mutation pairs (its baseline
allows 83) at 152 sites from 15 domains, against 208, 708 and 16 at `2990cf6b`. The same survey at `760c79bb` finds fields touched in 82 and the
constructor in 63 of its 207 commits, close to the issue's separate Oct 27–Nov 8
analysis (81 and 62).

### Isolated feature changes

`feature_isolation` answers #178's question directly: how many files does a change
to one feature touch? It uses the fitness gate's
[domain policy](../ci/arch-fitness/policy.json) as committed at the revision. For a
revision older than the policy, pass one with `--policy FILE`; without either, the
section is absent. `ci/rust_modules.py` gives each Rust file its domain by following
`mod` declarations from the policy's crate roots, `#[path]` and `include!` included,
marks files reached only through `#[cfg(test)]` as tests, and leaves out modules behind a
flag the policy fixes to off for the crate. A path that exists only
in an older commit gets the module its name implies.

A surveyed commit is a **feature change** when it changes production Rust of at least
one domain in the policy's `features` layer, and an **isolated** one when it changes
exactly one. For the isolated ones the section reports the medians of:

- `files`: every changed path, with tests, locales and docs. Renames are not
  detected, so a move counts as two;
- `production_files`: changed Rust files that are not tests;
- `outside_files`: the production files outside the feature's own domain, in the
  coordinator, services or shell. This is the amplification.

A **confined** change has no outside file. `overall` and `windows` use the same
windows as above; `changes` in the full report lists every feature change for audit.
Only a commit's shape is seen: a refactor confined to one feature counts, and a
feature delivered with a second feature's change does not. Before Nov 8 the first-parent
history holds direct commits and feature integrations, later mostly pull requests, so
compare windows with that in mind. Small windows hold few isolated changes (21, 9 and
19 below).

At `3f7d33bd`, by window, oldest first:

| | Nov 7 | Nov 7–20 | Nov 20–Dec 25 |
| --- | ---: | ---: | ---: |
| Feature changes | 58 | 36 | 47 |
| Isolated | 21 (36%) | 9 (25%) | 19 (40%) |
| Median files | 19 | 8 | 14 |
| Median production Rust files | 14 | 4 | 5 |
| Median files outside the feature | 9 | 2 | 2 |
| Confined to the feature | 1 (5%) | 3 (33%) | 7 (37%) |

At `760c79bb` (with the same policy) the 207-commit medians were 8 files, 7
production files and 3.5 outside, with 12 of 66 isolated changes (18%) confined.
That window includes the project's first days of small direct commits, so it is not
a like-for-like "before".

### Function length

`function_trend` summarises function lengths at the newest commit of each window and
at the first commit of the oldest one, newest first, with production and test code apart (test
files, `#[test]` functions, and functions, modules and impls under `#[cfg(test)]`). It
counts functions over 100, 200 and 300 lines. This is advisory: Clippy's cognitive complexity and the file cap are the gates.

| Production functions | `dd191da0` | `d82b2586` | `111d5a8e` | `3f7d33bd` |
| --- | ---: | ---: | ---: | ---: |
| Count | 3,093 | 7,029 | 12,672 | 14,512 |
| Median / p95 lines | 12 / 59 | 13 / 61 | 14 / 80 | 13 / 76 |
| Over 100 lines | 33 (1.1%) | 80 (1.1%) | 392 (3.1%) | 395 (2.7%) |
| Over 200 lines | 4 | 8 | 65 | 63 |
| Largest | 487 | 575 | 462 | 461 |

The largest function shrank (863 lines just before PR #200, 462 after it), but long
functions became more common between Nov 8 and Nov 10, before that PR: 94 functions
over 100 lines at `760c79bb` and 381 at `c6d5a2bb`, the last commit before it. Their
number has been flat since. The file-size cap does not prevent them. `largest_functions` in the full report ranks them.

## Owners and lifetimes

The baseline's `repo_tab_field_references` inventories **every** top-level field
and the files referencing `self.field`/`tab.field`. Those are lexical references,
including tests, not writes; aliases, other receiver names and nested access
are missed. Use it as an audit index, then inspect actual transitions. The
following groups record intended ownership and important dependencies; they
are a migration map, not new nested public bags of fields.

| Owner / lifetime | Current state and transition sites | Dependencies / reset rules |
| --- | --- | --- |
| Tab identity and jobs / tab | `path`, `name`, `tx`, `_jobs`, `rx`; `mod`, `messages`, `lifecycle` | Mutation key and cancellation scope; suspend replaces sender/receiver so old results disconnect |
| Loading / live interval | `opened`, `life`, `reads`, `work_read`, `submodules_read`, `recheck_after_load`, `shown`, `loading`, `load_started`, `load_times`, `reload_again`, `load_error`; `load`, `lifecycle` | Read ordering, watcher setup race, doctor timing; resume reads again |
| Repository and graph / reload | `refs`, `history`, `history_index`, `has_more`, `loading_more`, `log_from`, `log_order`, `history_gen`, `log_stream`, `work`, `commits`, `graph`, `graph_labels`, `graph_messages`, `graph_badge_index`, `index`; `load`, `graph_view` | Operational history remains unfiltered; paging uses history generation; suspend drops caches/stream |
| Repository metadata / reload | `worktrees`, `worktree_root`, `stashes`, `stash_picks`, `remotes`, `submodules`, `lfs`, `lfs_locks`, `lfs_storage`, `unity`, `identity`, `identity_requests`, `identity_read` | Linked worktrees share refs but not checkout/index; partial stash selection and locks have separate owners |
| Forge/review / selection | `hosting`, `forge_selection`, `forge_remotes`, `forge_generation`, `forge_repository_generation`, `gerrit`, `prs` (`pr_view::PrList`: the list, its wait, its error and when it was asked for), `ci`, `weakened`, `dco`, `collisions`, `issue_work`, `owners`, `fence`, `drift`, `forks`, `authorship`, `history_filter`; feature modules, `forge_selection`, `load` | Selection invalidates reads; same-repository outstanding mutations can settle; never replay continuations on another forge |
| Selection/detail / view | `selected`, `stash_view`, `scroll_to`, `detail_hash`, `detail`, `detail_error`, `extras`, `all_files`; `navigate`, `detail`, `load` | Reload resolves selection by hash; detail replies must still match |
| Central pages / view | `diff` (`diff::DiffView`), `structural_slot`, `compare`, `pr_view`, `pr_focus` (`pr_view::PrFocus`), `ci_view`, `reflog`, `versions`, `doctor`, `pr_drafts` (`pr_review::PrDrafts`), `compare_requests`, `file_view` | PR/CI/diff mutually exclusive transitions; per-view request checks; PR drafts survive view changes |
| Navigation / tab | `nav`, `nav_jump`, `pending_goto`; `navigation`, `navigate` | History records places after frame actions; gone changes are skipped; paging can resolve pending selection |
| Editors/workflows / open editor | `rebase`, `rebase_commits_request`, `drop_menu`, `split`, `absorb`, `stacks`, `release`, `hotfix`, `package`, `reword` | Blocking editors prevent view changes; push/undo continuations retain exact plans |
| Conflict/test workflows / operation | `conflict`, `conflict_generation`, `conflict_checks`, `target_watch`, `keep_both`, `bisect`, `parallel`, `rerere`, `decisions_pending`, `test_lane`, `rehearsing`, `interactions` | Conflict generation rejects old editor answers; running tests/operations prevent suspension |
| Commit editor / persisted draft | `commit_editor` (`detail::commit_editor::CommitEditor`: message, amend, focus and whether the draft was restored), `reword`, `compose`, `ai`, `skip_hooks`, `detached`, `dialog` (`dialogs::DialogSlot`), `guide` | Lazy tabs must not overwrite drafts; commit success clears composed message; one-shot hook bypass |
| Search/diff preferences / view or tab | `search`, `find`, `reading` (`diff::Reading`: how diffs are read), `folding`, `fold` | Query/debounce/current view and diff request identity; folding/render caches are independent |
| Operations / active step or retry | `push_flow`, `credentials`, `last_op`, `error_card`, `busy_op`, `op_started`, `running`, `waiting`, `activity`, `network_failed`, `update_submodules`; `operations`, `running`, `push` | One mutation at a time; credential retry retains preconditions; cancellation/checkout notifications settle once |
| Timeline/agents / persisted history | `timeline`, `timeline_view`, `timeline_error`, `agent_calls`, `avatars_hinted` | Undo guards HEAD and refs; agent approval/execution shares the operation runner |
| Presentation / frame or tab | `status` (`notice::StatusLine`), `branch_filter`, `sidebar_jump`, `sidebar_reveal`, `focus_branch_filter`, `focus_wip`, `keys_blocked` | Explicit effects from feature controllers; application dialogs own key blocking |
| Network/watch / live interval | `last_fetch`, `fetched_at`, `fetch_time_asked`, `network_paused`, `watcher`, `watches`, `watch_cancel`, `resuming`, `resume_select`, `resume_diff`, `poller`, `counting_worktrees`, `recount_worktrees`, `counted_at`, `fs_rx`, `fs_pending` | Offline policy, scoped watchers, debounce and generation ordering; suspension disconnects results |
| Terminal / tab including parked/hidden | `terminals`, `active_terminal`, `terminal_open`, `terminal_error` → terminal owner | Agent/custom launch and handoff share add/select/error transitions; hide preserves shells; closing/dropping releases owned PTYs |
| Composition / tab and parked tabs | `popouts`, `ghost`, `queued`, `dropped_patch`, `open_request`, `open_when_done`, `parked`, `parked_status`, `agents`, `bakeoff`, `finished`, `custom` | Explicit coordination with window/worktree lifecycle; parked active terminals prevent idle suspension |

### Terminal writes audited for this extraction

Before extraction, `terminals.rs` initializes/toggles/starts/closes/selects;
`agents::start_launch` and `custom_commands::run_custom_in_terminal` duplicate
the append → select last → clear error → show sequence. Handoff writes selection
and visibility after successful paste. `apply` directly writes selection, while
`popout::views` hides the panel. `worktree_tab` observes running shells to prevent
suspension. Tests also inject/clear PTYs. These collaborators must use the owner's
methods; its fields must remain private so future code cannot repeat that sequence.

## Typed boundaries

`root_action_variants` in the JSON lists all root actions. `apply` routes these
to feature handlers plus orchestration (popout interception, operation queueing
and fence gates). Terminal actions move behind one feature enum in this slice;
other features should follow only with a coherent owner and explicit effects.

Operation producers include `actions`, dialogs, `commit_actions`, `rewrite`,
`surgery`, `stack`, `release`, `hotfix`, `partial_stash`, `gerrit`, `forks`,
`agent` and error fixes. They build `operations::OperationPlan`s.
`state::{Undo,PendingOp,UndoEntry}` and `Action::{Ops,UndoableOps}` carry them.
`operations::{run_ops_ex,run_steps_guarded}` execute, retry and record them;
`running`, `offline`, hooks, activity and fork guards also inspect them.

Saved and queued steps are argv lists with internal markers:
`operations::{EXPECT,EXPECT_SYMREF,EXPECT_TREE,TRY}`, `gerrit::{CHECK,AMEND}`, the
fork guards and the others in the table below. Expectations run before mutation;
best-effort steps and credential retry indices have different semantics. Only the
typed model reads and writes the markers (#193). Timeline records serialize
`UndoEntry` with `undo`/`redo: Vec<Vec<String>>`, optional guarded HEAD pair,
defaulted id and agent. This disk format stays as it is: see "The saved format
stays version 1" below.

Push preflight acts on a push written as `push`, with `-c` settings before it at
most. No producer writes one any other way, but an edited timeline can: inside a
best-effort step, or behind other global options.
`collect_command_envelopes` refuses such a plan before its first step runs.

### Operation sentinel inventory

Internal steps are marked by sentinel strings, NUL-prefixed so no Git argument
can collide with them (#193). The checked-in inventory is `INVENTORY` in
`src/repo/operation_plan/sentinel_table_tests.rs`, and this table mirrors it.
`sentinel_inventory_tests.rs` scans production `src/` for string constants and
inline literals that start with NUL followed by a letter. It skips `#[cfg(test)]`
items and files named as tests. It reads ordinary single-line literals only, not
values built with `concat!`/`format!` or continued over lines. The test fails,
and says what to add, when the scan and the inventory disagree. It also fails
when a step marker's producer-shaped sample does not decode as listed, when a
step marker's sample decodes to anything but its own typed variant, or when any
inventoried marker, followed by any number of operands, decodes as `Step::Git`.
Another test fails when a row below is missing, or when its persisted or decode
column disagrees with the inventory.

| Constant | Owner | Value | Role | Persisted by a producer | `Plan::decode` |
|---|---|---|---|---|---|
| `EXPECT` | `src/repo/operation_plan/expectations.rs` | `\0expect` | step | yes (most undo/redo guards) | `Expectation::Ref` |
| `EXPECT_SYMREF` | `src/repo/operation_plan/expectations.rs` | `\0expect-symref` | step | yes (HEAD-move undo, restack in a worktree) | `Expectation::Symref` |
| `EXPECT_TREE` | `src/repo/operation_plan/expectations.rs` | `\0expect-tree` | step | yes (staged-stash undo) | `Expectation::Tree` |
| `TRY` | `src/repo/operation_plan/expectations.rs` | `\0try` | step | no (issue start runs plain) | `Try` |
| `TRIED` | `src/repo/operation_plan/expectations.rs` | `\0tried\0` | output prefix | no | not a step |
| `EXPECT_FOLD_SAFE` | `src/repo/operation_plan/expectations.rs` | `\0expect-fold-safe` | step | no (fold undo is a HEAD move) | `Expectation::FoldSafe` |
| `EXPECT_FOLD_IGNORED` | `src/repo/operation_plan/expectations.rs` | `\0expect-fold-ignored` | step | no | `Expectation::FoldIgnored` |
| `EXPECT_HTTPS_ROUTE` | `src/repo/operations.rs` | `--gitcraft-expect-https-route` (not NUL) | step | no (sign-in retry, in memory) | `Expectation::HttpsRoute` |
| `CHECK` | `src/gerrit.rs` | `\0gerrit-review` | step | no | `Expectation::GerritStack` |
| `AMEND` | `src/gerrit.rs` | `\0gerrit-amend` | step | no | `GerritAmend` |
| `APPROVED` | `src/push_preflight.rs` | `\0push-preflight` | step | no (in-memory plan id) | `ReviewedPush` |
| `FIX` | `src/push_preflight.rs` | `\0push-preflight-fix` | step | no | `PreflightFix` |
| `MARK` | `src/repo/forks/guard.rs` | `\0fork-destination` | step | yes (fork rebase undo/redo) | `Expectation::ForkDestination` |
| `CHECKOUT_MARK` | `src/repo/forks/guard.rs` | `\0fork-checkout` | step | yes (fork checkout undo/redo) | `Expectation::ForkCheckout` |
| `PUSHED_TIP` | `src/repo/forks/guard.rs` | `\0fork-pushed-tip` | placeholder in a push lease | no (bound to an OID before saving) | `Git` |
| `APPLY` | `src/git/repository_tools/tracking.rs` | `\0tracking` | step | yes (tracking undo/redo) | `TrackingApply` |
| `GHOST_MERGE` | `src/repo/ghost/plan.rs` | `\0ghost-merge` | graph stand-in hash | no | not a step |
| `WIP_HASH` | `src/repo/mod.rs` | `\0wip` | graph stand-in hash | no | not a step |
| `PREFIX` | `src/repo/resolver/graph.rs` | `\0parked:` | graph hash prefix | no | not a step |

`Plan::decode` (`model.rs`, decoding in `model_decode.rs`) is exhaustive over
these markers. Each well-formed step decodes to its own variant carrying its
parsed operands: preconditions (including `GerritStack { base, head }`,
`ForkDestination(json)` and `ForkCheckout(json)`) under `Step::Expectation`,
and `Try`, `ReviewedPush { id, evidence }`, `PreflightFix { id, fix }`,
`GerritAmend { args }` and `TrackingApply { json }`. `GerritAmend` takes any
operands, because `gerrit::amend_args` owns the shape of an amend and refuses a
bad one at dispatch. A known marker with operands its producer never writes
decodes to `Step::Malformed(Operands { marker, count })`. Any other first word
that starts with NUL, such as a graph stand-in hash, decodes to
`Step::Malformed(UnknownMarker)`. Only a step that starts with a Git word is
`Step::Git`. The decoded view is read-only, and the saved argv and its format
stay as they are. The executor runs `Malformed` exactly as it ran these steps
when they decoded as `Git`. `model_parity_tests.rs` checks every marker with up
to five operands, and every fixture step, against the earlier decode: each
must still take the same executor branch.

Producers build plans with `OperationPlan` (`model_encode.rs`, re-exported from
`repo::operations`). They add typed steps (`expect_ref_at`, `expect_checkout`,
`git`, `try_git`, ...) and `encode` them to the `Vec<Vec<String>>` argv that is
run and saved. `git_op` and `git_ops` do both for plans of Git commands alone.
There is a method for every step kind `Plan::decode` reads. The fork markers
stay private to `forks::guard`, so `expect_fork_guard` takes the step that
`Destination::step` or `CheckoutDestination::step` built and checks it with
`guard_of`. The git layer mostly hands back plain data, which the repo side makes
steps of: Git commands (`git::stack`, `file_metadata::executable_plan`,
`dvc::pull_steps`) go in with `git_all`, and the JSON requests of
`repository_tools::tracking` with `tracking_apply`. Only
`repository_tools::routes` builds its guarded push itself. Gerrit's push is
the same: `gerrit::review_push` builds it and `repo::gerrit::review_ops` puts
its check before it. `encoded` is only for steps that were saved before and are
repeated, wrapped or undone, such as the retry of a checkout that files were in
the way of.

Every plan the executor runs is built that way. Code that asks what a saved step is
uses `Plan::decode`, or one of the questions in `model_saved.rs`
(`is_expectation`, `is_internal`, `is_reviewed_push`, ...). That covers dispatch,
sign-in retries, hooks, dialog previews, push preflight and echoes, the agent's
approvals and the envelope check. `sentinel_use_tests.rs` fails when production
code outside the model names a step marker constant of another file, spells a step
marker out, or asks with `starts_with` whether a word starts with NUL.

Tests next to the producers (`plans_argv_tests.rs`, `argv_tests.rs`, ...) pin
the exact argv of the converted plans with undo and redo steps, taken before they
were converted. Plain commands built inside a dialog or a menu, such as adding a
remote, and the ref checks before an approved push have no pin of their own.
`model_encode_tests.rs` checks that `Plan::decode` reads every built step back as
itself, at its own index, in any sequence.
`model_encode_kinds_tests.rs` builds each kind with empty, marker-looking and
non-ASCII operands, and `model_encode_coverage_tests.rs` fails when a kind in
the inventory has no builder method. `check_plan.py` runs the tests of the model
alone with bare `rustc`.

#### The saved format stays version 1

The typed model is a view of the saved argv, not a second format. Timeline files
keep `UndoEntry.undo` and `redo` as argv with `store::VERSION = 1`:

- What a typed step encodes to is byte for byte what was saved before, so files
  written by older builds and by this one are the same format, and either build
  reads the other's. A migration would have nothing to convert, and could lose
  entries.
- Reading an old entry needs no dual path: `Plan::decode` reads each step when it
  runs. A marker it does not know, or one with the wrong operands, is `Malformed`,
  which Git refuses: never a step that is skipped.
- `store::load` refuses a file with a higher version, and the tab then works
  from memory and never writes over it. A later format change has to raise
  `VERSION`, read version 1, and add its fixtures beside the version-1 ones.

`timeline/plan_replay_tests.rs` checks this on real repositories: an entry
without the later fields is undone and redone, and a newer file stays as it is.
It also checks what a plan that stopped partway leaves to undo and redo.
`operation_plan/real_git_tests.rs` runs plans that are canceled between or
during steps, meet a ref that moved, need a sign-in at a step in the middle, or
mix optional and required steps.

Version-1 persistence fixtures live in `src/repo/operation_plan/fixtures/v1/`,
and `legacy_fixture_tests.rs` checks them. Fixture steps copy the shape their
producers emit. `timeline.json` is a full timeline file with commit (HEAD move),
staged-stash, restack (worktree symref), fork checkout, fork rebase, tracking and
outside entries. It holds exactly the sentinels that are persisted today.
`live_only_steps.json` holds the step markers that never reach disk. These two are
canonical, because `store::save_to` writes `serde_json::to_string` output, so they
must round-trip byte for byte. `timeline_legacy_fields.json` predates optional
fields (`folder`, `root_redo`, entry `files`/`redo_child`/`receipt`, `UndoEntry`
`id`/`agent`, and `heads` in one entry). It decodes with defaults and round-trips
semantically. Re-serializing it writes those defaults out, so its bytes cannot be
stable. `undo_entry_mixed_try.json` is synthetic, in the same legacy shape. No
current producer persists a `TRY`, because issue start runs it unrecorded. It keeps
the mixed optional/required redo that the pre-#200 model test decoded, along with
its sign-in retry semantics. Each fixture step is checked
against its expected `Plan::decode` classification. Where a producer is reachable
from a test (`undo_entry`, `expect_*`, `try_step`, `repo::gerrit::review_ops`), the
fixture steps are compared with its output. The fixtures are pinned to
`store::VERSION = 1`, so a format bump has to add v2 fixtures beside them.

Background work flows through `messages::{JobSender,Msg,spawn}`, `then` and the
tab job scope. Reload/paging use read/history generations; diff/rich/rendered,
conflict, compare/PR selection, forge and watcher requests have their own checks.
PR/CI polling and remote watchers add timers. The shared `spawn_or`, `then` and `forge_then`
answer every request, a lost one too, while the feature decides invalidation. Test A→B→A, close/reopen, suspend/resume and late errors, not just
different-query success. [Async request ownership](async-requests.md) lists each flow's
owner, stale/fresh witness, invalidation and cancellation, and the gaps found, all fixed (#195).

## Tests, coverage and resource evidence

Use `cargo +1.95.0 fmt --check`, `cargo +1.95.0 clippy --locked --all-targets --
-D warnings` and `cargo +1.95.0 test --locked` for the final combined candidate.
Platform-specific checks still need their platforms. This refactor changes no
process-control code; tests must use owned child handles, never host-wide PID
selection. Terminal transition tests should use inert terminal fixtures before
the existing owned-PTY launch/handoff tests.

Existing test families: `repo::popout`, `repo::custom_commands`, `repo::agents`
(including handoff), `repo::bakeoff`, `repo::worktree_tab`, `repo::lifecycle` and
`terminal` cover the affected integration boundaries. Reload/navigation/diff/PR/CI,
operations/forks and timeline tests protect adjacent flows. Overlapping reloads, late replies,
credential retry after partial completion, cancellation and undo after a restart were covered
since; [the finished state](validation/architecture-178-final.md#178-item-by-item) names the
tests and what is still missing.

[Workflow coverage](cpu-workflows.md) reports historical 116,833/159,467
instrumented lines (73.26%, rounded in the issue to 73.3%). This includes inline
test bodies, is not current production-only coverage, and excludes other cfg
builds. Several remote/tool tests can return early without fixtures. A
[newer measurement](validation/architecture-178-final.md#coverage-and-tests) covers 76.4% of the
production lines on Linux. Weak paths include PTY I/O, external
credentials, native GPU/events, SSH/WSL, forge and lifecycle races.

Use the existing [workflow benchmarks](cpu-workflows.md),
[process baselines](process-orchestration.md) and [backend baselines](git-backend.md)
for load/reload, graph, diff, staging, navigation, transports and concurrent tabs.
Capture immutable binaries with identical frozen inputs; alternate before/after,
exclude compilation/profiling from timings, record CPU versus elapsed separately.
Historical results are not new measurements of this candidate. Terminal selection
and collection transitions add no polling, transport calls or tasks; measure
those directly and retain the final validation evidence alongside this document.
SSH/WSL and platform resource claims require their real hosts and remain unmeasured
when unavailable.

## Convention for new feature work

1. Put state **and** constructor/reset/result/teardown invariants in the feature
   module with private fields. Avoid exposing `&mut Vec<_>` or public mutable
   state that lets collaborators bypass transitions. Read-only views and narrowly
   scoped I/O methods are fine.
2. Give the owner a typed action enum. The root enum and dispatcher contain one
   explicit feature route. Keep ordering/gates visible; avoid global registries,
   downcasts and string-based service lookups.
   To change another feature's state, call the method its owner has for it; add one there
   when there is none. The [fitness gate](architecture-boundaries.md) refuses a new direct
   write to a field another domain owns.
3. Render from the owner and explicit borrowed inputs (`path`, context, settings,
   dock state). Return typed effects for genuinely cross-feature coordination;
   do not pass the entire mutable tab into the owner.
4. Keep palette contributions beside the feature, in its `palette.rs` (see
   [Command palette contributions](#command-palette-contributions)). Compose them at
   named positions to preserve deterministic order and shortcuts. Adding a local
   feature action should not require editing root fields, constructor or dispatcher.
5. Keep Git/forge/process I/O below the UI; preserve bounded jobs, cancellation,
   offline policy and persisted formats. Dependency direction is window/tab →
   feature → Git/forge/terminal services; services must not depend on `RepoTab`.
6. Review central edit count and cross-module writes alongside metrics. Rust
   privacy and clear ownership complement the mandatory physical file-size cap.

The feature-local follow-up in this phase adds `TerminalAct::Hide`: the existing
Hide button expresses an idempotent hide intent even if another event already
hid the panel. It changes the terminal owner, its tests and its tab strip, with
**zero edits** to `RepoTab` fields, constructor, root action enum or dispatcher.
The toolbar/key still toggles (and focuses an existing popout) as before.

Issue #194 applies the same route to six older families: `DiffAct`, `ComparisonAct`,
`FileViewAct`, `RewriteAct`, `SurgeryAct` and `DraftAct` each live in an `act.rs`
of their feature, with the match that applies them. The root enum went from 227
to 171 variants and the dispatcher from 463 to 341 lines; a new action of one of
these families edits only its feature. A snapshot of the composed command palette
(`core_seams/palette_snapshot.txt`) pins that the move changed no entry.

Issue #194 also gives "a page takes the big area" one transition. A feature that opens a
page calls `RepoTab::take_central_area(CentralPage::…)` (`core_seams/central_area.rs`)
instead of clearing the other pages' fields itself. `CentralPage` names the page that opens.
A private table lists what each page closes, with the old exceptions: going back to the
graph keeps a conflicted file's diff, and the file view closes only the tour, a diff and a
conflict. `diff_split::leave_pages` became `CentralPage::Graph`. Before the change,
`central_area_tests.rs` pinned what each opener closes over a tab with every page open, and
the pin did not change. The move removed 43 cross-feature `RepoTab` mutation pairs from the
fitness baseline (251 to 208). Selecting a reflog entry, the forge selection's
invalidation, the review document and a storyboard card's code followed later, each with
its row pinned on the old code first, and then the editors that split a commit, move
changes or distribute fixes. Still written by hand, by the coordinator: what opening a
comparison closes (`RepoTab::compare`), what selecting a commit or a stash closes
(`navigate.rs`), and the lenses that `prepare_repo_action` closes before some actions. The
fixups before a push (`push_preflight.rs`) open the rebase editor too, but close only the
diff.

The same issue then gave these their owners. Their fields are private to their feature,
except `DiffView`'s, which the rest of `repo` can still name to read them. The fitness gate
refuses most writes from there, but not one through an untyped closure parameter (`tab` in
a completion), which it cannot attribute. The others go through methods, for example these:

| Owner | What others call |
| --- | --- |
| `detail/commit_editor.rs` `CommitEditor` | `write_commit_message`, `clear_commit_message`, `restore_commit_message`, `focus_commit_summary`; `summary()`, `amending()` and the like to read |
| `detail/commit/reword.rs` `Reword` | `open_message_editor`, `fill_message_editor`, `close_message_editor` |
| `pr_view/list.rs` `PrList` | reads as a slice of pull requests; `retire_pr_list`, `apply_pending_prs` |
| `pr_review/drafts.rs` `PrDrafts` | `restore_pr_texts`, `settle_pr_drafts` |
| `pr_view/focus.rs` `PrFocus` | the numbers of its reads, and the head shown only for a comparison |
| `diff/open.rs` `DiffView`, `diff/reading.rs` | `open_diff` (`core_seams/diff_navigation.rs`), `close_diff`, `jump_in_diff`, `unpick_diff_lines`; `diff_marks` for a feature that fills a gutter |

Four seams are the coordinator's own, for what every feature does:

- **Running an operation outside `RepoTab::op`** (`running/lifecycle.rs`): `begin_op` or
  `begin_op_anew` (which also forgets the operation a sign-in would run again), then
  `end_op`; `hold_busy` and `let_go_busy` for a step that isn't timed; `toast`;
  `queue_action`. Say how it ended, then call `busy_op_released`, which starts what waited.
  A worktree to open afterwards goes through `open_worktree_after` (`running/then_open.rs`).
- **Leading to a commit** (`navigate/reveal.rs`): `reveal_row`, `mark_commit`,
  `select_no_row`, `follow_selected`, `scroll_to_row`, and `start_navigation_step` for a
  step back and forward can undo.
- **Saying something in the status line** (`notice/line.rs`): `say`, `say_nothing`,
  `add_to_failure` or `extend_failure` for more about the failure shown, `reword_status`
  when the words shown change.
- **Opening a dialog** (`dialogs/slot.rs`): `show_dialog`, or `open_dialog`
  (`dialogs/preview.rs`) for a confirmation whose effect is read first and for a new
  worktree. A feature changes what its own dialog holds through
  `dialog_mut`, and closes it with `close_dialog_if`, which leaves one opened since alone.
  An answer that comes in the background asks `may_open_late` before it shows a dialog,
  unless it replaces the waiting dialog it opened itself (`PushLoading`, `BundleLoading`).
  With another dialog open by then it shows nothing, counts as dismissed, and the status
  line says that nothing was started. `ask_to_sign_in` (`https_recovery.rs`) does the same
  for a sign-in, and a blocked checkout falls back to the ordinary explanation of a failure.
  A push that follows an operation already done is given to `follow_with_push`
  (`operation_plan/follow.rs`), which starts it once no dialog is open.

`RepoTab::status` and `RepoTab::dialog` can be read as the `Option` each one is. Only
these methods can put something in them, as what is inside is private to those two files;
code in `repo` could still empty or swap the whole field. Which dialog a feature may touch
is a convention, as `dialog_mut` hands out whichever is open.

### A behavior added without a central edit

The task context's pinned commit ranges and "Run in terminal" are the worked example. The
ranges (`worktree_tab/task_context/ranges.rs`) and the commands (`run.rs`) are new files of
that feature, with one new `TaskAct` variant. `RepoTab`'s fields, its constructor, the root
`Action` and the dispatcher did not change. Its commands run in the terminal feature's tab.
A feature may not depend on another, so it asks the `RepoTab` for that with
`run_in_terminal(name, command, ctx)`, which the terminal domain implements in
`custom_commands/run.rs`: that one method, split from the custom commands' own, is the only
Rust code it changed outside the feature. (Running commands that make repositories of their
own later showed that every custom command got `GIT_DIR` in a linked worktree; the fix is in
`custom_commands/program.rs`, for all of them.)
The [validation evidence](validation/architecture-194.md) has the counts before and after,
what each doesn't say, and the speed comparison.

The [validation evidence](validation/architecture-178.md) records that phase's
before/after metrics, source equivalence, local checks, timing smoke results and
limitations; the [results](architecture-results.json) now hold the latest survey
(see [change amplification](#change-amplification)). The owning boundary reduces four central state
fields to one and four root variants to one; the other hotspots were left to PR #200 and
#193, #194 and #195.

### Command palette contributions

The palette's repository entries come from the features that own them (#178 §4). A feature
has a `palette.rs` next to its action enum that returns its entries as
`PaletteContribution`s (label, hint or keys, `Action`) and decides from explicit inputs
whether they apply: `owners::palette::items(&self.owners)` offers "Check CODEOWNERS" only
when there is a CODEOWNERS file, `lfs_storage::palette::transfers(self.lfs)` only in an LFS
repository. When the decision needs several facts of the tab (the hotfix branch prefix and
the checked-out branch, HEAD and the CI forge), the contributor is a `&self` method of
`RepoTab` in that `palette.rs`. Some older contributors are still `*_palette_item(s)`
methods elsewhere in their feature (bisect, test lane, custom commands, versions, insights,
task context, conflict decisions, terminals, offline mode). `RepoTab::additional_palette_items`
(`core_seams/palette_actions.rs`) only composes: one line per named position, in palette
order. The coordinator's own commands (behaviour runs and linked copies; staging,
committing and search; reload and cleanup; the folder; the forge page; new branch and tag)
are functions beside it, private but for the forge page. There is no registry; the order is the order of those
lines. `palette/mod.rs` puts the selection's entries, the everyday commands, the branch verbs
and the keyboard commands before these, and drops a later entry whose label repeats an earlier one.
Its everyday commands (`command_items`) are composed from contributors in the same way, some of
them shared with `additional_palette_items` (reflog, submodules, LFS transfers, CI, the forge
page). The verbs bound to a key of their own (staging, committing, undo, redo, stashing, search,
reload), the folder and new refs are still written there.

To add an entry, put it in the owning feature's `palette.rs` (create one, declared from the
feature's module, if it has none) and add one line where it belongs in
`additional_palette_items`, or extend an existing contributor of that feature at the
position it already has. An everyday entry goes into `command_items` instead, where local CI,
email, dev containers and patches are: an entry in both lists is shown at its position there.
`core_seams/palette_snapshot.txt` pins every entry the composed
palette emits in four repository contexts (label, hint, keys and intent, in order). Those
contexts leave most gates closed, so `core_seams/palette_gates.rs` pins the slots of the
gated contributions (rerere, submodules, LFS, hotfix, release, new refs, and among the
everyday commands the forge page, submodules, LFS and CI) and what the
rerere, hotfix, release and LFS fetch entries run; extend it when a new entry is gated. Record the snapshot again
(`GITCRAFT_WRITE_PALETTE_SNAPSHOT=1`) only for an intended palette change, and review its
diff. Each contributor that is a free function is one item visible beyond its domain, so
the architecture baseline's export budget of that domain grows with it (declared in
`ci/arch-fitness/increases.json`).
