# Parking recovery: durability audit (#205)

Scope: the merged implementation of `src/resolver/park.rs` and `src/resolver/park/`
(PR #200), plus the agent-run record in
`src/repo/resolver/parking/record/persistence.rs`. This audit was done by reading the
code. It describes what each transition writes, flushes and renames, where a crash can
stop it, and what restart finds then. No process was killed and no power was cut for the
first version of this audit. Since then, real processes are killed
([Kill and restart](#kill-and-restart-slice-3)) and power cuts are simulated
([Simulated power cuts](#simulated-power-cuts)); see [What is not proven](#what-is-not-proven).

Labels: **[code]** read from the code at the cited function. **[observed]** measured on a
real system (named). **[believed]** documented or widely reported platform behaviour that
this repository has not tested. **[gap]** a weakness found here and not fixed in this
slice.

## Primitives

| Primitive | Where | What it does |
|---|---|---|
| `atomic_write(path, bytes)` | `journal/receipts.rs` | Writes `path.pending` (create, truncate), `sync_all`, renames it over `path`, then `sync_dir(parent)`. Boundaries: `atomic-temp-synced`, `atomic-renamed`, `atomic-parent-synced`. |
| `record(dir, phase)` | `journal/receipts.rs` | Reads every receipt first (`latest`), creates `journal-v1/` if needed, `sync_ancestors(journal-v1)`, then `atomic_write(journal-v1/<n:08>.json)`. Receipts are append-only. |
| `latest(dir)` | `journal/receipts.rs` | Reads receipts in name order. Only `*.json` counts, so a `.pending` temp file is never a receipt. A torn **final** version-1 receipt is copied to `.torn` and replaced with `Uncertain`. Any other unreadable receipt, or an unknown version, is an error. |
| `sync_dir(dir)` | `journal/dirs.rs` → `crate::dir_sync::sync` | Flushes a directory's entries. Unix: `fsync` on a read-only fd. Windows (since this slice): `FlushFileBuffers` on a directory handle opened with `FILE_FLAG_BACKUP_SEMANTICS` and `FILE_ADD_FILE` access, or `FILE_ADD_SUBDIRECTORY` if that is denied. Before this slice it did nothing on Windows. The outcomes are as follows. If another process holds the directory without write sharing (`ERROR_SHARING_VIOLATION`), the open is tried 5 times, pausing 20, 40, 60 and 80 ms, then the call fails. Access denial is never retried. If the open succeeds but the flush answers error 1, 50, 87 or 120, the result is `Flushed::Unsupported`: the filesystem does not implement directory flushes. That result is skipped with a diagnostic note, which `effects::note` keeps for the test and recording harnesses; production has no log. Any other flush error, including `PermissionDenied` from the flush itself, is a failure. |
| `sync_ancestors(path)` | `journal/dirs.rs` | `sync_dir` on `path` and then each parent up to the filesystem root. Parents are tried once, with no retry. Boundary `directory-synced` after each one. On Windows the climb stops at the first ancestor (never `path` itself) whose **open** fails. One reason is access denied for both entry-adding rights, which means this process cannot have created anything there. The other is `ERROR_SHARING_VIOLATION`: another process holds the directory without `FILE_SHARE_WRITE`. This was observed on `%LOCALAPPDATA%` during a harness run. A flush that was opened and then refused is never skipped. **[G8, fixed]** A held directory ends the climb only above gitcraft's store. A folder of the store (`gitcraft/` and everything under it: `parked/`, `parked-recovery/<id>/`, `resolver/`…) or the Git directory holding it (it holds the `gitcraft` entry) has an entry gitcraft created. Such a folder is opened patiently like `path` itself (5 tries, about 0.2 s). If it is still held after that, the operation fails with its path and a hint ("another process holds this gitcraft folder: close it and try again"). Before the fix, the climb stopped there and the entry stayed unflushed for as long as the other process held the folder. Access denial still ends the climb, because a folder this process may not add entries to holds nothing it created. The store is found by name: the deepest ancestor named `gitcraft` (`crate::agent::repo_file`). Live climbs (`sync_ancestors_of`) never use this rule. **[code; `ancestor_tests.rs`]** |
| `sync_existing` / `sync_file` | `journal.rs` | Opens an existing file without truncating it (write access on Windows, because `FlushFileBuffers` needs it) and calls `sync_all`. |
| `sync_tree(dir)` | `journal.rs` | Flushes every regular file under `dir` unless `durability::proven` shows it is already flushed and unchanged. Then `sync_dir` on every directory, children before parents. Errors on a non-regular entry. |
| `durability::copy` | `durability.rs` | `fs::copy` to a new owned output, `sync_all` (on Windows through a writable handle, after clearing and then restoring the output's READONLY bit), then `remember`: a content, identity and mtime stamp written with `atomic_write` under `durable-v1/`, plus `sync_ancestors`. |
| `publication::publish` | `publication.rs` | Makes a fresh `.gitcraft-restore-<n>/` directory next to the live file, copies the bytes there with `durability::copy`, then `sync_dir(staging)` and `sync_dir(parent)`. Re-checks the target, renames the copy over it, then `sync_dir(parent)`, `sync_dir(staging)`, `remove_dir(staging)`, `sync_dir(parent)`. |
| `pins::pin(ref, snapshot)` | `pins.rs` | Makes a snapshot and its ref durable; see [Git durability](#git-durability). `git rev-list --objects --no-walk` of the snapshot, its parents and what else the kept index, `AUTO_MERGE` and `MERGE_AUTOSTASH` name (the ids on its input: a command line on Windows can't hold those of a large merge), piped to `git pack-objects --incremental --non-empty objects/pack/pack` (Git flushes the pack and its index; `pack.window=0`, `pack.compression=1`: the user waits for it), then `sync_dir` on `objects/pack`, `objects` and the Git directory: boundary `snapshot-packed`. Then `git update-ref` (create only) and `pins::flush(ref)`: boundary `snapshot-pinned`. Both Git commands run with `-c core.fsync=committed,reference -c core.fsyncMethod=fsync`. |
| `pins::flush(name)` | `pins.rs` | `sync_file` on the file Git keeps a ref or `config` in, then `sync_dir` on its folder and each one above up to the Git directory: boundary `entries-synced:<name>`. A ref with no file of its own is in `packed-refs`: that file is flushed instead. With a reftable, `flush_tables`: every file in `reftable/` (a linked worktree's own too), then the folder; boundary `tables-synced:<name>`. |
| `pins::unpin(ref)` | `pins.rs` | `git update-ref -d` with the same settings, then `flush`. |

All renames use `std::fs::rename`. **[observed in the local 1.99.1 toolchain's
std source (`sys/fs/windows.rs`); toolchain-specific]** There it calls
`MoveFileExW(MOVEFILE_REPLACE_EXISTING)` first, and on access denial falls back to `SetFileInformationByHandle(FileRenameInfoEx, POSIX_SEMANTICS)`.
Other std versions may order these differently, and newer ones may try the POSIX-semantics rename first. Nothing here depends on the order. No rename asks for write-through. The rename itself is
not flushed. It becomes durable through the `sync_dir` calls that follow it.

## Park (`park::park`)

| # | Step (function) | Written | Flushed | Renamed |
|---|---|---|---|---|
| P0 | `locking::acquire` | `gitcraft/parked-locks/<id>` (created, never truncated) | no | no |
| P1 | `git update-index --no-split-index` (split index only) | live index (by Git) | Git's choice (see [Git](#git-durability)) | Git's choice |
| P2 | `reserve` | `gitcraft/parked/`, `parked/<id>/` | not yet | no |
| P3 | `record(Archiving)` | `journal-v1/00000000.json` | `journal-v1` and all ancestors, then the receipt file and its directory | `.pending` → `.json` |
| P4 | `archive::keep`: index | `<id>/index` + `durable-v1/<h>.json` | file, then evidence (atomic), then evidence ancestors | evidence only |
| P5 | `keep`: `trees`, `commit-tree` | loose objects, a temporary index | no: P6b packs the objects | Git's choice |
| P6 | `keep`: raw files, state files | `raw/<path>`, `MERGE_HEAD`… (+ evidence each) | each file and its evidence; `raw/` subdirectories not yet | evidence only |
| P6b | `keep`: `pins::pin(refs/gitcraft/parked/<id>)` (since G7's fix; before: a plain `update-ref` within P5), then `pins::intact`: what bringing it back will need is there, or it is refused while nothing has changed | a pack, ref | the pack, then the ref, then their folders | Git's choice |
| P7 | `keep`: manifest | `parked.json`, with `atomic_write` (since slice 3; before: `std::fs::write` in place) | the temp file, then its directory | `parked.pending` → `parked.json` |
| P8 | `unchanged`, `in_the_way` (reads only). On error: `forget_locked` (see [Forget](#forget-parkforget_locked)) | — | — | — |
| P9 | `sync_tree(dir)`, `sync_ancestors(dir)` | — | every unproven file (`parked.json` again), every archive directory, all ancestors | — |
| P10 | `record(Archived)`, `unchanged`, `record(Clearing)` | receipts 1, 2 | as P3 | as P3 |
| P11 | `git reset --hard -q HEAD` | live worktree, index, removes `MERGE_HEAD`… | Git does not flush worktree files. Index only with `core.fsync=index` | Git's choice |
| P11b | `restore::sync_cleared`, boundary `cleared-worktree-synced` (since G7's fix; best effort: a failure is noted) | — | a reftable first (`flush_tables`: the reset writes `ORIG_HEAD` there), then the files that differed from the branch, tracked files written since the reset began (Git may write one again with the same bytes), their folders, the index; with `--autostash`, `refs/stash` and its log, where the reset puts the stash | — |
| P12 | `clean_baseline` → `atomic_write(clean-baseline.json)`, `sync_tree`, `record(Parked)` | baseline, receipt 3 | yes | yes |

What restart (`park::list` → `discovery::manifest` → `journal::recover_locked`) finds after
a stop at each point:

- **Before P3 completes:** `parked/<id>/` exists with no receipt. If a `.pending` file
  exists, it is ignored. `manifest` sees no `parked.json` and `latest == None`, so it
  returns `Ok(None)` and nothing is listed. The live worktree has not been touched. The
  empty reservation stays on disk. **[code]**
- **P4–P6:** the archive is partial and `latest == Archiving`. `manifest` sees no
  `parked.json` and returns `Ok(None)`, so nothing is listed. The worktree is untouched.
  After P6b, `refs/gitcraft/parked/<id>` can exist with no listed archive. Nothing finds it
  automatically, and nothing removes it after a crash: `forget_locked` runs only on
  returned errors. Since slice 3, `list_all` reports such a reservation as incomplete and
  the resolver tab names its folder and ref. **[G1, decided: the user removes them]**
  Orphans are never removed automatically, not even old ones under the lease. The worktree
  was never cleared, so at the crash the reservation held only copies. But the user may have
  aborted or reset the merge since then. Its `raw/` copies, index and `MERGE_HEAD` can then
  be the only remaining copy of partly resolved work, and nothing on disk shows whether that
  happened. A cleanup cannot tell a useless orphan from a last copy. So removal stays
  `forget`, on the user's request, after the tab's notice. The cost is the wasted space,
  which the notice names. **[code; pinned: after a real kill at every archiving boundary,
  `checks/kill.rs` asserts that listing changes no byte under the fixture (reservation,
  ref and lock included) before `forget` runs]**
- **After P7, before P9 (process kill):** `parked.json` is complete and
  `latest == Archiving`. `manifest` returns the archive and `recover_locked`
  (`_ => Ok(true)`) lists it, even though the worktree was never cleared. Bring back is
  then refused by `blocker_clean`, because the merge state files are still live
  (`busy_with`). Drop to branch works and creates the branch from the snapshot.
  **[code; real kills at `archive-manifest-written`, `archive-reachable`, `phase:Archived` and `phase:Clearing`, `checks/kill.rs`]**
- **Inside P7 (kill after the temp file is flushed, before the rename):** `parked.pending`
  exists, `parked.json` does not. Same as P4–P6. **[code; real kill, `checks/kill.rs`]**
- **After P7, before P9 (power loss):** `parked.json` was published by a flushed temp file,
  a rename and a directory flush, so it is either absent (same as P4–P6) or complete.
  **[G2 fixed in slice 3]** Before that, it was written in place and could be torn; a torn
  manifest made `manifest` return `Err("Invalid recovery manifest …")` and `list` fail for
  every archive of the repository. Archives written that way can still exist, so
  `manifest` now treats an unreadable manifest whose last receipt is `Archiving` as an
  incomplete reservation: not listed as an archive, its manifest left untouched, and reported
  by `list_all` with its folder; the resolver tab then tells the user (once per change)
  where its folder and ref are, so they can be removed (`forget` removes both). The
  worktree was never cleared at `Archiving`, so nothing is hidden that is not still live.
  Past `Archiving`, or with no receipts at all (a legacy archive whose worktree may have been
  cleared), it still fails closed. **[code; `checks/discovery.rs`]**
- **After P9, before P10:** everything archived is durable, but the latest receipt is still
  `Archiving`. Same as "after P7, process kill".
- **P10 (`Archived` or `Clearing` durable) and during P11:** the archive is complete and
  durable before the reset starts. A partial reset can leave the worktree half-cleared.
  Restart lists the archive. Bring back is refused (`blocker_clean`: the operation is in
  progress, or the worktree is dirty) and points the user to the archive. Raw bytes,
  index and metadata are in `raw/`, `index` and the state files. **[code]**
- **After P11, before P11b completes:** the worktree is clean, but Git did not flush it. After power
  loss it may hold stale or partly written files. They can be recovered from the archive.
  With no baseline, `clean_bytes_guard` falls back to the `cat-file --filters` bytes, which
  is more conservative. **[code]**

## Bring back (`restore::bring_back`) and copy resume (`transaction`)

| # | Step (function) | Written | Flushed | Renamed |
|---|---|---|---|---|
| R0 | `acquire`, `locate`, `identity`, `validate_required`, `latest` | — | — | — |
| R1 | `capture_untouched` | evidence for read-only tracked files, index and state files | evidence (atomic) and its ancestors | evidence |
| R2 | `record(Restoring)` | receipt | yes | yes |
| R3 | `git checkout -q --no-overwrite-ignore` (if needed) | worktree, index, `HEAD` | `pins::flush_head` right after it: `HEAD` (not one that is a link) and a reftable; boundary `head-synced`. The rest in R7 | Git's choice |
| R4 | `git read-tree -m -u head snapshot^{tree}` | worktree, index | Git's choice | Git's choice |
| R5 | `transaction::prepare` → `atomic_write(restore-plan.json)` | full before/after images of every tracked file (a submodule is a folder there, and is left out: until this slice no merge beside one could be brought back) | yes | yes |
| R6a | `resume`, index entry | `index.lock` (create_new), then evidence | lock file, evidence | `index.lock` → `index`, then `sync_dir(git dir)` |
| R6b | `resume`, other entries → `publish` | `.gitcraft-restore-<n>/bytes`, evidence | copy, staging and parent before the rename; parent and staging after it | copy → live path |
| R7 | `verified`, `sync_live` | — | every live tracked, changed or raw file unless proven; index, `HEAD` and state files; then `sync_ancestors_of` every distinct file parent, deepest first, and the git dir. On Windows a live parent this process may not add entries to is skipped. Neither the restore nor Git, running as this process, can have created anything in such a directory. A parent that another process holds without write sharing fails the restore, and the archive is kept. | — |
| R8 | `record(Restored)`, `record(Cleanup)`, `retire` | receipts | yes | see cleanup |

Restart in `bring_back`, when `latest` is `Restoring`, `Restored`, `Cleanup` or
`Uncertain`:

- **R2–R4 (no plan):** if `verified` passes, the work is done (see R7). Otherwise, Git is
  retried only when `blocker_clean` proves the worktree is still in its parked state. A
  partly applied checkout or read-tree fails that check and gets `guidance(dir)`: manual
  recovery, archive kept. **[code; documented in RECOVERY.md]**
- **R5–R6 (plan durable):** `resume` checks every entry against its exact before or after
  image (bytes and attributes), and the archive sources against the after image, before it
  writes anything. Then it applies only the entries that are still in their before state.
  Repeating it is harmless. A user edit (neither image matches) stops it with no writes.
  **[code; recording harness]**
- **Stop between creating `index.lock` and renaming it:** on restart `resume` sees
  `index.lock` and refuses. The lock is never adopted or removed. Manual step: confirm Git
  has stopped, then remove the lock. **[code]**
- **Stop inside `publish`:** a `.gitcraft-restore-<n>/` directory remains next to a live
  file. A retry makes `<n+1>` and never adopts the old one. The leftover shows as an
  untracked entry in the worktree. `blocker_clean` uses `--untracked-files=no`, so the
  leftover does not block a retry. **[code; RECOVERY.md]**
- **After all copies, before `Restored`:** `verified` passes, then `sync_live` runs, the
  receipt is written and the archive is retired. **[code]**
- **R7 cost (G3, fixed in this slice):** in #200, `sync_live` called `sync_ancestors`
  once per tracked file: (tracked files × path depth) directory flushes, most of them
  repeats. On Windows a directory flush took about 0.4 ms on an idle NTFS NVMe volume and
  about 2 ms right after a rename **[observed]**. At that cost, 10,000 files at depth 8 come
  to about 30 s. `sync_live` now flushes the files first, then each distinct directory once
  (`journal::sync_ancestors_of`). The guarantee is the same: every directory above a live
  file is flushed before `Restored` is recorded. The recording harness now sees fewer
  `directory-synced` boundaries.
- **Why `sync_live` still flushes every tracked directory:** `sync_live` cannot know which
  directories changed. Git's `checkout` and `read-tree` create and rename files anywhere
  between the current branch, `HEAD` and the snapshot, and their changes are not recorded.
  On restart, `sync_live` runs again with no record of which steps already ran. The copy
  plan lists only gitcraft's own writes. Restricting the flush to the `diff-tree` paths
  plus the plan entries would miss directories that Git's branch switch changed. So each
  distinct directory is flushed once instead.

## Cleanup (`journal::retire` / `retire_paths`) and drop (`park::drop_to_branch`)

| # | Step | Written | Flushed | Renamed |
|---|---|---|---|---|
| C1 | `retire`: `pins::pin(refs/gitcraft/parked-recovery/<id>)` if missing, else `pins::flush` of it before a move | ref (a pack only for an archive older than G7's fix) | yes | Git's choice |
| C2 | `retire_paths`: `create_dir(parked-recovery/<id>)` (or `reserve`) | empty directory | not yet | no |
| C3 | `rename(parked/<id>, parked-recovery/<id>/parked)` | — | — | directory, inside the common Git dir |
| C4 | `sync_ancestors(destination)`, `sync_dir(destination parent)`, `sync_dir(source parent)` | — | both sides of the rename | — |
| C5 | `pins::unpin(refs/gitcraft/parked/<id>, <snapshot>)` (conditional). A failure is noted and tried again by the next listing: all else is done by then, so another program's `packed-refs.lock` makes neither Bring back, a drop nor a listing fail | ref | yes | — |
| D1 | `drop_to_branch`: `sync_tree`, `record(Dropping{branch})` | receipt | yes | yes |
| D2 | `git config branch.<b>.description` (since G4's fix, before the branch exists), `pins::flush(config)` (best effort: a failure is noted, since a lost description loses no work), `pins::pin(refs/heads/<branch>)` (if missing, else `pins::flush`), `retire` | config, ref | yes | Git's choice |

- **Stop after C2:** an empty reservation. Restart (`recover_locked` → `retire` →
  `retire_paths`) accepts an **empty** destination and renames into it. It refuses a
  non-empty one ("collision"), and both copies are kept. **[code; journal tests]**
- **Stop after C3, before C4 (power loss):** **[believed]** on journaling filesystems
  (ext4, xfs, btrfs, NTFS) a rename is one logged metadata operation. After recovery the
  archive is either at the source or at the destination, not both and not neither.
  `locate` and `identities` scan both places, so either outcome is found, and `retire`
  finishes the move. FAT and exFAT do not journal, so this does not hold there.
- **Stop before C5:** both refs exist. Restart repeats `retire`. It removes the original
  ref only while it still points at the snapshot. **[code]**
- **The `D2` description (G4, fixed):** before the fix the description was written last,
  after `retire`. A stop between the two left the branch and the retired archive without
  it, and nothing wrote it on restart, since a retired archive is never dropped again. Now
  `drop_to_branch` checks the branch first: it must be missing, or still at the snapshot.
  Then it writes the description, which names the archive's retired path. Only after that
  does it create the branch and retire the archive. So no stop leaves a drop's branch
  without its description. A stop before the move leaves the archive in `parked/` with its
  `Dropping` receipt. It stays listed, and the next drop reuses the receipt's branch name,
  writes the same description again, and goes on. A stop after the move is finished by
  listing (`recover_locked` → `retire`): the description is already there. The description
  can name the retired path a little early: before the move, or while a collision there
  stops the move. Git does not flush config writes, so `drop_to_branch` flushes the file
  before it goes on; if that fails, it notes it and goes on. Branches
  dropped before this fix can still lack the description. Rewriting it at list time would
  also bring back a description the user removed on purpose, so it is not done. The row
  menu shows the path either way. **[code; real kill at `git:config branch.`; for every
  kill case `checks/kill.rs` asserts that each branch a drop made has the description]**

## Forget (`park::forget_locked`)

This runs after a park that failed with an error once its folder was reserved, and on the
user's request for an incomplete reservation (`forget`). Until #205's G5 fix it deleted the
ref first, then called `std::fs::remove_dir_all(parked/<id>)`, with no flush and no fixed
order. **[G5, fixed]** A crash during that recursive removal could leave `parked.json`
without `journal-v1/`: `latest == None` then listed it as a parked merge while the worktree
was never cleared, its ref already gone, so Drop to branch would have pointed a branch at a
snapshot no longer pinned against garbage collection. Now (`park/forgetting.rs`):

| # | Step | Written | Flushed | Renamed |
|---|---|---|---|---|
| F0 | a tombstone of the same id left by an earlier forget is removed | — | no | no |
| F1 | `rename(parked/<id>, parked/.forgetting-<id>)` (retried 5 times over about 0.2 s on Windows access denial: a file in it held without delete sharing), boundary `forget-tombstoned` | — | — | the folder, within `parked/` |
| F2 | `sync_dir(parked/)`, boundary `forget-tombstone-durable` | — | `parked/` | — |
| F3 | `pins::unpin(refs/gitcraft/parked/<id>)`, only while no folder `parked/<id>` exists | ref | yes | — |
| F4 | `remove_dir_all(<tombstone>/journal-v1)`, boundary `forget-journal-removed`; `remove_dir_all(<tombstone>)`, boundary `forget-removed` | — | no | — |

`discovery::archives` (and so `identities`, `listing` and `Fixture::proof`) skips every entry
of `parked/` named `.forgetting-*`, whatever it holds; `locking::acquire` refuses an id with
that prefix, so no archive can be named like one. `discovery::listing` first calls
`forgetting::sweep`: for each tombstone, under its id's lease, F3 then F4 again. A sweep that
fails or finds the lease busy is noted and retried by the next listing; it never fails the
listing, since a tombstone is never listed.

- **Stop before F1, or F1 refused:** nothing changed; the folder and ref are as the failed
  park left them (an incomplete reservation, or a listed archive whose merge is still in
  progress: see P4–P10). **[code; real kill, `checks/kill_forget.rs`]**
- **Stop after F1, before F2 (process kill):** the rename is done; a tombstone and the ref.
  Never listed; the next listing deletes the ref and the tombstone. **[code; real kill]**
- **Stop after F1, before F2 (power loss):** **[believed]** on journaling filesystems the
  rename is one logged operation: after recovery the folder is whole under one of its two
  names, and the ref was not yet touched. Either is consistent. FAT and exFAT do not journal
  renames.
- **Stop after F2, before or after F3:** a tombstone, with or without the ref. The order
  (rename durable before the ref is deleted) means a folder never outlives its ref: a ref
  left behind is never listed and is deleted by the sweep. The ref's deletion is flushed
  before F4 (since G7's fix), so a power cut should never bring it back with no tombstone left
  to delete it. **[code; real kills; the simulated power cuts don't cover forget]**
- **Stop during F4:** part of a tombstone (after `forget-journal-removed`: `parked.json`
  without `journal-v1/`, exactly the state G5 listed). Never listed; the sweep removes the
  rest. The removal is not flushed: power loss may bring parts of the tombstone back, under
  its name, and the sweep removes them. **[code; real kills]**
- **A tombstone whose id was put aside again** (ids are random per run, `resolver::run_id`,
  so only by hand): the sweep leaves the new reservation's ref alone (F3 is skipped while
  `parked/<id>` exists) and removes only the tombstone. **[code; unit test]**

## Agent run record (`record/persistence.rs::keep_record`)

The order is: `ws.preserve()` (keeps the scratch worktree), `create_dir_all(dir)`, then
`receipt(agent-archive-v1.json)`: a unique temp file with `create_new`, `sync_all`, a
rename and `sync_dir(dir)`. Then `Workspace::keep` copies `original/` and `resolved/`, then
`sync_tree(dir)` (files are flushed through a writable handle on Windows), then
`receipt(run.json)`. `read_record` falls back to the version-1 intent when `run.json` is
missing or invalid.

- **[G6, fixed]** `dir` (`gitcraft/resolver/<id>`) used to be created with
  `create_dir_all`, and nothing flushed its entry in its parent (or `resolver/` in
  `gitcraft/`). After power loss the whole record directory could be missing, even though
  the receipts in it were flushed. `keep_record` now calls `park::create_reachable(dir)`:
  `create_dir_all`, boundary `record-dir-created`, then the journal's `sync_ancestors(dir)`.
  That flushes `dir` and every ancestor (a real `FlushFileBuffers` on Windows), with the
  store rule of G8. All of this happens before the first receipt is written. A failure
  fails `keep_record`, and the scratch worktree is still preserved. Since this fix the tab
  also lets go of it (`parked_work_kept`): its error names the folder, and closing the tab
  no longer removes it. That explicit removal ignored the preservation. This was already
  true of any earlier `keep_record` failure. **[code; real kills,
  `checks/kill_record.rs`]**
- Windows: `sync_dir` in this file did nothing before this slice. It now flushes, like
  the journal's, and `sync_tree` flushes every directory of the kept copy strictly. If a directory
  of the copy cannot be opened for flushing, `keep_record` now fails on Windows. That
  happens, for example, while another process holds the directory without write sharing.
  Before this slice it was skipped silently. The scratch worktree
  is still preserved in that case.

## Git durability

The default for Git 2.53 is `core.fsync=committed,-loose-object` (per `git help config`).
Only pack files are flushed. **Loose objects, refs and the index are not**, and Git never
flushes a folder it created or renamed an entry in. The park snapshot and staged commits come
from `commit-tree`, so they are loose objects, and their pins are refs. **[G7, fixed]** Before
the fix, after power loss a snapshot ref could be empty or missing, or point at a missing or
empty object, even though the archive's `raw/`, `index` and metadata were durable
**[observed: [simulated power cuts](#simulated-power-cuts) of the code before the fix]**. Drop
to branch then failed, and an empty ref made every listing of the repository fail once its
archive was retired, because Git neither writes nor deletes a broken ref.

`pins.rs` now makes each pin durable, in this order: the objects, the ref, then whatever
relies on them (`Archived` and the reset, the archive's move, the original ref's deletion).

- **Why a pack, and not `core.fsync=loose-object`.** The snapshot needs objects that this
  put-aside did not write: what the user staged, and the two commits being merged, possibly
  made moments before. Git does not write an object it already has, so the setting never
  flushes those. Flushing their files here is not possible on Windows, where Git makes them
  read-only and `FlushFileBuffers` needs write access. A pack covers all of them, Git flushes
  it by default (in versions before 2.36 always), and it takes one flush instead of one per
  object. Git looks an object up in packs first, so a torn loose copy beside it does no harm.
  `--incremental` leaves out what is in a pack already: a second pin writes nothing.
- **What is covered.** The snapshot commit, its parents (the commit checked out, the one
  brought in, what was staged), and all folders and files of each. Also what only the kept
  index and state files name: each version of a conflicted file, a base Git made up from
  several included, the tree of Git's own merge (`AUTO_MERGE`), and the changes a merge with
  `--autostash` set aside (`MERGE_AUTOSTASH`). Those that are lost are left out. If Git can't
  pack them all (one is damaged), what is lost or unreadable is left out, then all but the
  snapshot, the commit it goes on and what was staged. **Not** the history before the commits,
  and not the user's own branches: those are as durable as the user's Git makes them.
- **What the ref does not keep.** Garbage collection doesn't know the kept index. A made-up
  base or Git's own merge, which are in no commit, can be removed once they are old enough
  (two weeks by default) **[observed: Git 2.56.1]**. Bring back then still restores the
  files, index and merge state byte-exact; only showing that base again fails. So `pins::check`
  does not refuse for these. This was so before G7's fix too.
- **The user's settings.** `-c` replaces the user's own `core.fsync` and `core.fsyncMethod`
  for these commands only, so `core.fsync=none` or `writeout-only` does not weaken them.
- **Restart.** `bring_back` (before the `Restoring` receipt) and `drop_to_branch` (before the
  `Dropping` receipt) call `pins::check` for what they read: the snapshot's commit and its
  parents', every folder of it, of the commit it goes on and of what was staged, and each file
  in which the first or the last differs from that commit. Each object must be there with a readable header (`cat-file --batch-check`;
  one left empty or zeroed has none). If anything is lost they refuse, write nothing, and
  name the archive, whose `raw/`, `index` and state files need no Git object. Not looked for:
  a lost object of the incoming side that no differing file uses (Drop to branch then makes a
  branch whose merged-in history lacks it), and damage inside an object past its header:
  `read-tree` finds it.
- **Partial clones.** Nothing here fetches: gitcraft runs every reading Git with
  `GIT_NO_LAZY_FETCH=1`. What the clone left out is skipped when packing and never a reason to
  refuse, so putting aside and bringing back work offline **[real Git, Linux]**.
- **Refs lost by older versions.** Listing pins an archive in `parked/` again when its ref is
  gone, so garbage collection cannot remove the snapshot. A ref file that is empty or all
  zeros is removed first: it holds nothing. A retired archive whose snapshot is lost, or can't
  be packed, stays listed and no longer makes the listing fail.
- **Reftables.** Told to flush references, Git flushes a table before it writes its last bytes,
  and a table it merges out of several not at all, before it deletes those; `reset` and
  `checkout` do so too. A power cut then lost every ref, the user's branches included
  **[observed: Git 2.56.1, ext4, a cut right after each of the three actions, with the code
  before; with it, all refs were there]**. So all tables are flushed after each step that
  writes a ref. A cut within that step, as during any Git command there, can still lose them:
  the archive has the files. `CHERRY_PICK_HEAD`, `REVERT_HEAD` and `MERGE_AUTOSTASH` are in the
  tables then, not files the archive could copy, so such an operation isn't put aside.
  `ci/power_cut.py` has no
  reftable.
- **File names.** The clean baseline (P12) and `sync_live` need each tracked file's name. One
  that isn't UTF-8, or that `repo_path` refuses, also of a file the merge deletes, has the
  put-aside refused before P2; it was found out only after the reset before.
- **What a stop leaves of a ref.** A cut (or a kill of Git) while Git writes a ref can leave
  its lock file, and Git then refuses to write or delete that ref for good **[observed:
  simulated power cuts]**. A retired archive could not be pinned again, and the listing
  failed. A lock file at least 10 seconds old is removed, only for the archive's own two refs
  and the branch its drop is making. This is unlike `index.lock`, which is never removed:
  only the holder of the archive's lease writes these refs, always at the same commit, so no
  other write can be cut short.
- **The worktree Git writes.** What the clearing `reset` writes is flushed right after it
  (P11b), so from `Parked` on a power cut leaves a clean worktree and Bring back works. Before
  this, tracked files came back empty, and on btrfs the index too **[observed: simulated power
  cuts]**. A cut between the reset and that flush still leaves them so, as does one between
  `checkout` or `read-tree` (R3, R4) and R7. The archive has the bytes.

**[code; `checks/pins.rs` (order, refusals, real kill), `tests/snapshot_pins.rs` (real Git: every loose
object removed, objects emptied or removed, refs emptied, removed or packed, `--autostash`),
`tests/reftable.rs` (also from a linked worktree), `tests/repositories.rs` (real Git: a partial
clone offline, beside a submodule, 300 conflicts, odd names, a foreign lock)]**

## Platform assumptions

- **Linux ext4** (default `data=ordered`): `fsync` of a file flushes its data and inode.
  `fsync` of a directory makes creates and renames in it durable. A rename is atomic in
  the journal. All of this assumes barriers are on (not `nobarrier`) and that the device
  honours flush/FUA. **[believed]**
- **xfs:** the same model. A directory `fsync` is needed for new entries. **[believed]**
- **btrfs:** `fsync` goes through the log tree. A directory `fsync` persists its entries.
  Rename-plus-fsync durability on btrfs has had kernel bugs in the past. **[believed,
  uncertain]**
- **NTFS:** metadata (create, rename, delete) goes through `$LogFile`. File data is not
  journaled. `FlushFileBuffers` on a file flushes its data and metadata. **[observed:
  Windows 11 26200, NTFS on C: and D:]** `FlushFileBuffers` on a directory handle succeeds
  with `FILE_ADD_FILE` or `FILE_ADD_SUBDIRECTORY` access. With read-only access it fails
  with `ERROR_ACCESS_DENIED` (`dir_sync/tests.rs`). Standard users get `ERROR_ACCESS_DENIED`
  when opening `C:\Users` or `C:\Windows` for those rights. `C:\` grants only
  `FILE_ADD_SUBDIRECTORY`. Opening a directory for flushing requests write-class access, so
  it conflicts with any other handle on that directory that lacks `FILE_SHARE_WRITE`. Before
  ancestor climbs tolerated this (see `sync_ancestors`), 3 of 6 full recording-harness runs
  on this machine failed. The 2 runs whose logs were kept show that some other process held
  `C:\Users\Jonas\AppData\Local` that way, and the opens failed with
  `ERROR_SHARING_VIOLATION`. The
  directory being flushed is never skipped. When another process still holds it after the
  open has been tried 5 times (about 0.2 s), the
  operation fails and keeps the archive. **[believed, not proven]** A directory flush writes out the
  directory's index and the NTFS log up to the rename's records. This is the guarantee
  that renames depend on. **Rename write-through:** `MOVEFILE_WRITE_THROUGH` affects only a
  move done as copy-and-delete (across volumes), per Microsoft's `MoveFileExW`
  documentation. Every rename here is within one volume (same directory, a staging
  directory beside the target, or inside the common Git directory). The flag would add
  nothing, and std cannot set it without `unsafe`. So the code relies on NTFS's logged
  rename plus the directory flushes that follow it. The Windows policy "Turn off Windows
  write-cache buffer flushing" voids every guarantee here.
- **SMB shares and WSL `\\wsl$` (9P):** **[observed, Windows 11 26200]** On
  `\\localhost\D$\…` and on `\\wsl$\<distro>\tmp` (also `\\wsl.localhost`), files write,
  rename and flush, and the directory opens with `FILE_ADD_FILE`. But the directory's
  `FlushFileBuffers` answers `ERROR_INVALID_FUNCTION` (1). That result is
  `Flushed::Unsupported`: noted, then treated as done. Parking works there, but nothing
  makes those directory entries durable. That depends on the server: the SMB server's
  NTFS, or the Linux side of 9P. Run the ignored test
  `dir_sync::outcome_tests::a_real_smb_or_9p_directory_reports_unsupported_flush` with
  `GITCRAFT_TEST_UNFLUSHABLE_DIR` to repeat this.
- **ReFS, FAT32, exFAT:** `ci/windows_volumes.py` tries each on a virtual disk of its own, in
  CI's `recovery recording (windows-latest)` job. **[observed: Windows Server 2025,
  [CI run](https://github.com/JKamsker/gitcraft/actions/runs/51597582920/job/159483290071)]**
  - **ReFS:** a merge is put aside and brought back byte-exact, every directory flush succeeds,
    and the kill/restart cases of all 38 boundaries pass there.
  - **FAT32 and exFAT:** putting aside is refused before anything changes. They answer
    `GetFileInformationByHandleEx(FileIdInfo)` with `ERROR_INVALID_PARAMETER` (87): files have
    no lasting identity there, and the evidence for a restart is bound to one. An agent
    resolves such a merge in place, as before; it just can't be put aside.
- **Cloud-filter folders:** **untested.** If such a filesystem answers one of the
  "not implemented" codes (1, 50, 87, 120), the flush is skipped with a note, as on SMB.
  Any other error fails the operation and keeps the archive. FAT and exFAT do not journal
  renames.
- **APFS (macOS):** std's `sync_all` uses `fcntl(F_FULLFSYNC)` **[code: std
  `sys/fs/unix.rs`]**, which also flushes the drive cache. A plain `fsync` would not. The
  same call is made on directory descriptors. **[believed; macOS not run for this
  audit]**
- **All platforms:** other processes such as antivirus, indexers and editors can hold
  handles without `FILE_SHARE_DELETE`. That makes a rename over a live file, or of the
  archive directory, fail on Windows. The operation then returns an error and keeps the
  archive. **[code: errors propagate; not a crash concern]**

## Kill and restart (slice 3)

`checks/kill.rs` runs each case as a real owned child process of the test binary, aborted
with `std::process::abort` right after the named effect; `checks/kill_child.rs` holds the
child and its spawn. The parent waits for that one child, then restarts through production
`list`, `bring_back`, `drop_to_branch` and `forget`. For every case: tracked, untracked and
ignored files, the index and `MERGE_HEAD` are byte-exact, live or in a discoverable archive;
`list` gives the same answer twice and lists exactly this archive (or nothing, for the first row); the outcome below is asserted for each boundary; an `index.lock` the child left is neither adopted nor
removed; after the archive is dropped to a branch, listing and dropping again change no
byte under the fixture. **[observed: Windows 11 26200 NTFS, local runs; CI runs it on Linux and Windows in the `recovery recording` job]**

| Killed after | Restart finds |
|---|---|
| P2 `archive-reserved`, P3 `phase:Archiving`, P4 `archive-index-copied`, P6 last `archive-metadata-copied` and a `raw` copy, P6b `snapshot-packed`, `update-ref refs/gitcraft/parked/…` and `snapshot-pinned`, P7 manifest temp flushed | Not listed as an archive but reported as incomplete (`list_all`; the tab tells the user its folder and ref); live worktree untouched; `forget` removes the reservation and ref. Nothing removes them automatically |
| P7 `archive-manifest-written`, P9 `archive-reachable`, P10 `phase:Archived`, `phase:Clearing` | Listed; bring back refused (merge still in progress); drop to branch keeps it |
| P11 `git reset`, P11b `cleared-worktree-synced`, P12 `phase:Parked` | Listed; brought back byte-exact |
| R1 evidence, R2 `phase:Restoring`, R5 `restore-plan-durable`, R6b `destination-temp-durable` / `destination-published`, last `restore-copy-applied`, R7 `live-restore-synced`, R8 `phase:Restored` / `phase:Cleanup` | Brought back byte-exact (resumed against the plan where one is durable) |
| R4 `git read-tree` (no plan yet), R6a `index-lock-synced` | Bring back refused with the archive's path (`Interrupted recovery at …`); drop to branch keeps it |
| C1 recovery ref and `snapshot-pinned`, C3 `archive-moved`, C5 original ref removed; D1 `phase:Dropping`, D2 branch description (`git:config branch.`), branch ref, both `snapshot-pinned`, `archive-moved`, original ref removed | Listed; brought back byte-exact (after a restore, listing finishes the move); after the drop, the recovery ref and archive are kept, the original ref is gone, and every branch a drop made (the killed one included) has its description (G4) |

`checks/kill_forget.rs` kills a refused park (the user's file is where the merge's branch
has one, so `in_the_way` refuses it after the manifest is written) at each forget step:
after its last Git call before forgetting, F1 `forget-tombstoned`, F2
`forget-tombstone-durable`, F3 the ref deletion, F4 `forget-journal-removed` and
`forget-removed`. Killed before F1, the archive is listed, bring back is refused (merge still
in progress) and drop to branch keeps it. Killed at any later step, nothing in `parked/` but
the tombstone is left, `identities` is empty, and the first `list_all` returns nothing and
leaves no tombstone and no ref; a second listing and `forget` change no byte. The live
worktree, the user's file and the untracked file stay byte-exact throughout.

For the rows that are not listed, `restart` also asserts G1's decision: the listings change
no byte under the fixture. The reservation, its ref and its lock all stay until `forget`.

`checks/kill_record.rs` kills the agent run record's folder creation (G6,
`create_reachable`) at three points: `record-dir-created`, the first `directory-synced` (the
record folder's own flush) and the last one (the topmost ancestor). Restart finds the folder
(a process kill keeps it), the worktree and `list_all` unchanged. Making it reachable again
flushes it and at least `resolver/`, `gitcraft/` and the Git directory, and changes no byte.

`checks/kill_cases.rs` adds two cases after a kill. A foreign file placed where the archive
would move (C1–C2) makes `list` (after a restore), bring back and drop refuse with
`Recovery archive collision: <path>`, leaving both the foreign file and the archive
byte-exact; once the user moves it away, recovery completes. A receipt of an unknown version
after a kill at R2 makes `list`, bring back and drop refuse with an error naming the receipt,
writing nothing; a torn legacy final receipt is kept as `.torn`, read as `Uncertain`, and
recovery completes.

## Simulated power cuts

`python3 ci/power_cut.py` (Linux; root or passwordless sudo for the loop mounts; CI runs it in
the `test` jobs) puts a merge aside, brings it back and drops it with **real Git** in a repository on an
ext4 image (or xfs or btrfs, with `--fs`) mounted through a loop device. At the first and last of each kind of boundary it
copies the image. The copy holds what the kernel had sent to the disk by then. What was
written but never flushed is missing or empty in it, as after a power cut. The image is
mounted with `commit=600` (xfs has no such option), and the run takes seconds, so the kernel's own timers flush
nothing by accident. Each copy is then mounted where the image was, the filesystem replays its journal,
and production code restarts from it (`tests/power_cut.rs`).

The merge's objects are left unflushed, as Git leaves them, while the worktree's files, index
and merge state are flushed one by one, since a cut that loses the user's own unflushed edits says
nothing about parking. The merge is made with `--autostash`, over a change of the user's that Git stashes. For every
cut, before anything is listed (listing may repair):

- a ref the run had reported durable points at the snapshot, a branch a drop reported made is
  there with its description, and the stash the cleared merge put back is whole.

Then:

- either nothing is listed and the worktree, index and merge state are byte-exact, or the one
  archive is listed with all of them byte-exact, and its snapshot, each version of the
  conflicted files and Git's own merge are whole;
- Bring back restores them byte-exact. It may refuse, keeping the archive, only midway: from
  the manifest to P11b, and from the `Restoring` receipt to R7;
- Drop to branch then works, with every file's bytes on a branch that has its description.

**[observed: Linux 6.18, Git 2.56.1; ext4, xfs and btrfs]** 102 cuts on each, all recovered
from. Bring back was whole after every cut from the flush of the cleared worktree (P11b) on,
and from the flush of the restored one (R7) on. It was refused, with the archive kept, for the 5
cuts between the manifest and P11b (the merge is still in progress) and for 12 (xfs: 15) between
the `Restoring` receipt and R7. Such a cut can leave the index torn: an earlier form of
`pins::check` read it, and then refused Drop to branch on xfs and btrfs, which these cuts
found; the check now never reads the live index (`a_torn_index_does_not_stop_a_drop`).
With the changes for G7 taken out again (an earlier run, with fewer cuts), 63 of 82 lost
the snapshot, on ext4 and on btrfs: every cut from the manifest on.

What this does not show: a disk that loses or reorders what it was sent (its own cache), torn
sectors, other filesystems, and a cut during `forget` or while an agent's run is recorded.

## What is not proven

- That any flush reaches stable media. That depends on the device and controller honouring
  cache flushes, and no power was cut for this audit.
- The on-disk effect of `FlushFileBuffers` on an NTFS directory. Only its success and its
  access requirements were observed.
- Real process termination anywhere but at an effect boundary. Since slice 3, `checks/kill.rs`
  aborts an owned child process (`std::process::abort`: no unwinding, no destructors, no
  explicit unlock) at one boundary of every transition above (38 boundaries: P2–P12,
  R1–R8, C1–C5, D1–D2; 6 more around F1–F4 in `checks/kill_forget.rs`; and 3 for the
  run record's folder in `checks/kill_record.rs`) and restarts through production entry points **[observed: Windows 11
  26200 NTFS; CI runs it on Linux and Windows]**. A kill inside a syscall (a half-done `write` or `rename`) is not
  produced, and Git is the recording fake, so a kill inside a real `git reset` or
  `read-tree` is not either. A process kill also keeps everything already handed to the OS;
  it says nothing about what a power cut keeps.
- Torn writes inside a sector, and reordering of writes that were not flushed. The analysis
  above assumes the worst case, any subset of unflushed writes, only for the items marked.
- How Git itself behaves when interrupted (checkout, read-tree, reset, update-ref) beyond
  its documented `core.fsync` defaults.
- The on-disk effect of flushes on ReFS, cloud-filter folders, WSL `drvfs` (`/mnt/c`) and macOS. On SMB and
  `\\wsl$` the directory flush is observed to be unsupported, so directory durability there
  depends only on the server.

Repeating the Windows observations: run the `dir_sync` and `ancestor_tests` unit tests (see
the PR) unelevated on Windows. The ancestor test walks up from `%TEMP%`, so it reaches
`C:\Users`, which denies entry-adding rights.
