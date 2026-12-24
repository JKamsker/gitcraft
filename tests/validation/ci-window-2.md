# Second 20-merge reliability window (#211, unit 211-5)

`python3 ci/ci_metrics.py --logs`, run 2026-12-24 at `dev` `2990cf6b`. The window is
the last 20 merges into `dev`, 2026-12-11T14:38:53Z to 2026-12-24T10:40:29Z: #286,
#274, #287, #288, #289, #291, #290, #266, #294, #293, #292, #298, #296, #295, #301,
#297, #299, #300, #302, #304. The first window was #240 to #258 (PR #265).

| Metric | First window | This window |
| --- | --- | --- |
| First-attempt pass rate, PR runs | 51% | 76% (45 of 59) |
| First-attempt pass rate, `dev` push runs | 75% | 95% (19 of 20) |
| Same-SHA flaky jobs | 10 | 3 |
| Release red on attempt 1 | 5 of 20 | 1 of 20 |

Of the 72 PR runs, 13 (18%) were cancelled by a newer push. The median time to the
first actionable failure was 12.2 minutes (longest 26.4). #266 alone accounts for 8
of the 14 failed PR runs: it was developed against native Windows CI.

## Every failed run, classified

A job log names each failure below. "Defect" means the change under test was wrong and
was fixed before it merged.

| Run | PR | What failed | Class | Cause and fix |
| --- | --- | --- | --- | --- |
| 44802224672, 44808151139 | #266 | architecture `visibility-budget` (os domain) | deterministic, defect | fixed in the PR |
| 44814615361, 44821076902 | #266 | its own `windows_policy` and `native_equivalence_tests`, and `file_comparison`, `standalone::save` and `standalone::ui` tests that copy a policy | deterministic, defect | fixed in the PR |
| 48780104067, 48785295142 | #266 | its own `windows_policy` tests | deterministic, defect | fixed in the PR |
| 48776498850 | #266 | `standalone::localization_tests::paired_standalone_catalogs_…` and `windows_policy::copy_tests::every_scope_copies_…` | deterministic, defect | fixed in the PR |
| 48793732383 | #266 | its own two `native_equivalence_tests` | deterministic, defect | fixed in the PR |
| 48772165802 | #274 | `palette_snapshot::composed_palette_matches_…` | deterministic, defect | fixed in the PR |
| 48876862665 | #293 | Windows Clippy: a helper unused on Windows; Linux: the count of the real OpenSSH client checks | deterministic, defect | fixed in the PR |
| 48796437832, attempt 1 | #274 | `resolver::flow_tests::a_merge_put_aside_…` (Linux) | flaky test | waited for a state the tab only passes through; #291 |
| 48804612371 | push `c6931187` (#286) | `file_comparison::…intent_to_add_…` and `standalone::model::…existing_result_…`, both "process timed out" | flaky, product | a PowerShell process per file policy; in-process since #266 |
| 48828381395, attempt 1 | #290 | `standalone::model::…existing_result_…` | flaky, product | as above; this run started before #266 merged |
| 48896291195, attempt 1 | #295 | `repo::tests::merging_and_rebasing_onto_a_branch_…` stalled | hang | the tested merge still had notify 8.2.1; the steps (drop a live tab, remove its repository) are those of the watcher deadlock fixed in #296. No stack was symbolized, so this is a match, not a proof. The test now also drains its tab |
| 48900056580 | #300 | `app::practice::…start_page_picker_…`, os error 32 | flaky test | the bare `remove_dir_all` of a drained repository met a file still held for a moment (a scanner, presumably); it now uses `remove_fixture`'s short retries (in #300) |

The only red Release (`c6931187`) failed in `CI passed for this commit`: the gate
refused a commit whose CI had failed. No release was red because it validated something
the pull request had not, which is #211's target.

## Scheduled runs

`ci_metrics.py` does not count nightlies. One of those on `dev` in the window failed:
run 51031120943 (2026-12-22, `97b9bb70`), in
`git::repository_tools::sharing::tests::diamond_donors_remain_visible_and_allow_independence`
("os error 2"). It is a product bug: the target name of a Windows rename did not always
end with a NUL, so one path length in twelve ran on into the memory after it. Fixed in
`08c8da7`, merged with #302.

## Older intermittent failures looked at again

- `push_preflight::…repaired_lfs_objects_are_uploaded_…` ("something it started kept its
  output open", run 48749593529). An ended child's drain window ran by the wall clock,
  while the I/O loop that reads its pipes also starts and reaps every other child. A loop
  held up for longer than the window found it over with the output still unread.
  `processes::tests::drain::a_held_up_loop_is_not_mistaken_for_output_kept_open` holds the
  loop up while an ended child's output is about to close, and failed with this message
  in 10 of 10 runs of the old code. The window now counts only the time the loop was there
  to read. This is a cause that fits, not a proven one: the CI log does not show whether
  the loop was held up in that run, instrumented local runs for #282 did not see it
  happen, and 240 concurrent pushes in the probe for #296 passed.
- `repo::timeline::tab_tests::changes_made_elsewhere_show_up_named_from_the_reflog`
  (Linux, run 42424817219, #178): undo left `main` checked out instead of the branch. It
  is a product bug: closing a tab dropped the write of its last timeline change when that
  still waited for a worker, so the tab opened next did not know the branch had been
  checked out. #305 (open at the time of writing) has the fix.
