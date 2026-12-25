# Issue #194: feature-owned `RepoTab` state, before and after

Before is `2990cf6b` (`dev` when the work started); after is `27474f98`. The
review fixes since then changed one count, the coordinator's exports (177 to 178: showing
the detail panel is shared now), and merging #319 added one more (179). With #311 merged too,
`diff` exports 156 items and `review` 120. The speed runs have none of this. How the
owners and seams are used is in
[Architecture](../architecture.md#convention-for-new-feature-work).

## State and writes

Measured with `gitcraft-arch-fitness report` and `ci/architecture.py` at each revision.

| Measure | Before | After |
| --- | ---: | ---: |
| Cross-feature `RepoTab` mutations, (domain, field) pairs | 208 | 108 |
| Sites of those mutations | 708 | 445 |
| Domains that make one | 16 | 16 |
| `RepoTab` fields | 253 | 238 |
| Constructor lines | 275 | 260 |
| Dispatcher lines | 328 | 328 |
| Root `Action` variants | 172 | 172 |
| Items the coordinator exports | 180 | 177 |
| Items `changes` / `diff` / `review` export | 106 / 150 / 116 | 108 / 153 / 119 |

What each one does not say:

- **Pairs and sites** come from a parser without type inference. It misses a write through an
  untyped closure parameter (`tab` in a completion) and through a macro body it can't parse,
  and counts some calls of a method that shares a mutating one's name. A pair says a domain
  writes a field, not that the write is wrong. `repo-core` may write everything and isn't
  counted. 25 of the 108 pairs left were `status` and `dialog`, which every feature sets;
  [they went later](#the-status-line-and-the-dialog).
- **Fields** fell because related ones moved into one type. The count says nothing about who
  may change them, and it isn't a goal of its own: `RepoTab` is the coordinator.
- **Constructor and dispatcher lines** are physical lines, comments included.
- **Exports** grew by the types `RepoTab` names for its new fields.

### The status line and the dialog

They followed in a change of their own, measured the same way. Before is `ee731202`.

| Measure | Before | After |
| --- | ---: | ---: |
| Cross-feature `RepoTab` mutations, (domain, field) pairs | 108 | 83 |
| Sites of those mutations | 447 | 152 |
| Domains that make one | 16 | 15 |
| `RepoTab` fields | 242 | 242 |

Here the count overstates it. Most features still say something and open dialogs as before,
through a method now. What changed is that nothing new gets in past the methods, also not through
an untyped closure parameter, that a failure's text is added to in one place, and that
dropping one's own dialog, but not another's opened since, is one call instead of a check
and a write.

## Touches of the central declarations

A commit "touches" one when its first-parent diff changes a line inside it. Before the change
the newest 69 first-parent commits touched one of the four in 14.5% of cases, the 69 before
them in 36.2%, and the oldest 69 in 81.2%. The refactor's own commits touch them too, so the
share after it is not evidence yet; compare the same window once 69 commits of later work
are in. A touch doesn't say the commit had to make it.

The worked example is the evidence there is. "Pin commit ranges and run a task context's
commands" changes 11 files of `worktree_tab/task_context`, its two locale files and
`custom_commands/run.rs`. It changes no line of the `RepoTab` struct, its constructor, the
root `Action` or the dispatcher. It is one feature, written by the authors of the seams.

## Behavior

- `core_seams/central_area_table.rs` got rows for a reflog entry, the review document, a
  storyboard card's code and another forge. They pass on the old production code.
- The owners have tests for what loading, closing, a worktree or account switch, another
  forge and a late answer do to them: `detail/commit_editor.rs`, `pr_view/list_tests.rs`,
  `pr_view/focus.rs`, `diff/reading.rs`, `running/lifecycle_tests.rs`,
  `navigate/reveal_tests.rs`, with the existing drafts, forge selection, settling and
  timeline tests converted to them.
- Real repositories and the headless window cover the changed flows: the surgery editors, the
  drafts, the commit box with the keyboard, the pull request selection and the task context.

## Speed

`ci/bench-cpu.py` over its 118 cases, release builds of both revisions, Linux x86-64 in a
shared 4-core container, the two versions run in turn with the same frozen inputs. The
highlighted text and colours are the same.

- Two runs of each, the lower one counted: the median case takes 1.4% more CPU time after,
  while the same binary differs from itself by 5.2% in the median case and by up to 80%.
- 22 cases looked over 10% slower there. They and the rest of their groups, 37 cases, were
  repeated four times each (one of them eight) with 15 samples and alternating order. In 35
  the median of all repeats is between 7.0% less and 2.7% more CPU time.
- `mcp/status-json-response` takes either 1.7 or 3.0 ms in both versions, and which one
  changes from run to run, so it says nothing about the change.
- `text/cap-50000-source-lines` is slower in all four runs, 9% in the median: 0.04 ms over
  50,000 calls of `highlight::cap_line`, under 1 ns each. That function and its caller did
  not change; the likely reason, not verified, is where the compiler placed the code.

This finds a large regression in the work measured, not one of a few percent, and it doesn't
measure frames, startup or memory.

SSH, WSL, Windows, macOS and a native GPU window are unmeasured.
