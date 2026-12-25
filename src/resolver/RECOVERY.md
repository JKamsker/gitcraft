# Parking recovery and implementation handoff

This implementation includes original slice `9cd34bd9e08084aa642040d331df1b72dc50c5b0`
and its safety-review repairs. Existing Parked/run/workspace schemas are retained.
Journal readers accept version 1 and 2; new receipts use version 2. Receipts are
written to a temporary file, synced, renamed, then their directory is synced (on Windows
too).
Temporary files are not receipts. A malformed final receipt with an identifiable
version-1 prefix is preserved as `.torn` and replaced with an explicit Uncertain
receipt. Interior corruption, unidentifiable versions, and unsupported versions
fail closed; preserve the archive and seek manual recovery rather than editing
journal history to assert success.

Before reset, archive files, directory entries and all ancestors are synced, and
live raw/index/operation bytes are checked again. Restore syncs live regular files,
index, metadata and affected directories before recording Restored. A Restored
receipt alone never proves that current live files match: restart verification
compares the original index, metadata, tree and raw bytes before retirement.

A restore copy plan records archive identity and exact before/after images of all
tracked files, original index and operation metadata. After interruption, Bring
back resumes these copies only when every captured target is still in one of its
permitted states, source bytes match, HEAD matches, and no index lock or unrelated
operation blocks it. User edits with different bytes stop all writes. No automatic
rollback reset can discard new work. An interrupted Git checkout/read-tree without
a durable copy plan is retried only with the existing clean/status/raw-byte guards;
otherwise it requires explicit recovery. Locks are never adopted or removed on
restart merely because their contents resemble the intended index.

## Recovering an uncertain state

The graph retains recovery rows after successful restore/drop. The row menu offers
**Copy recovery folder path**, **Bring it back**, and **Drop it (keep its files on a
branch)**. Drop preserves the Git snapshot on a branch and leaves byte-exact raw
files, original index and metadata in the archive; Git filters can make snapshot
bytes differ from the raw files. A branch description also gives the archive path.

If Bring back reports uncertainty, first save current worktree files (including
ignored/untracked files), the current index and operation metadata elsewhere. Stop
editors/Git operations. Remove an index.lock only after independently confirming
its owner has stopped. Restore the recorded preconditions before retrying, or use
Drop and recover selected raw files manually. The archive's `raw/`, `index`, and
operation files remain available; never replace a live index or operation metadata
while Git is running. A partially applied copy may resume directly; a partially
applied Git transition can require manual recovery. We do not promise automatic
rollback of an arbitrary interrupted Git command.

All foreground park/restore/drop/forget mutations and background reconciliation
hold a nonblocking OS file lock keyed by the common Git directory and archive id.
Independent handles/tabs share this lock. Busy discovery retains the row and skips
reconciliation; callers may retry. Locks live at `gitcraft/parked-locks/<id>` and
are permanent: never delete or replace their inode. OS handle closure releases
ownership without PID inspection. The lock stays outside both archive locations,
so moving the archive cannot split ownership. Internal helpers require their
caller's lease and never reacquire it. A receipt cannot recreate a missing archive.
Directory-only remnants cannot shadow a retained archive with `parked.json`.
A `gitcraft/parked/.forgetting-<id>` folder is an interrupted forget: what a failed
put-aside kept, being discarded before the worktree was cleared. It is never listed, and the
next listing deletes `refs/gitcraft/parked/<id>` (unless `parked/<id>` exists again) and
the folder.

Required raw files, index and recorded operation metadata must all be regular
files before any checkout, Restoring receipt or copy-plan publication. A missing
required source is a failed precondition, never an intended deletion image.
Repairing that source permits a clean retry. A subsequent interrupted mutation
retains explicit recovery state and must pass the restart byte guards.

Archives start at `<git-common-dir>/gitcraft/parked/<id>` and move to
`<git-common-dir>/gitcraft/parked-recovery/<id>/parked` (use the row menu's actual
path, especially for linked worktrees). Discovery scans both locations. Cleanup
pins `refs/gitcraft/parked-recovery/<id>` before movement, syncs destination and
source directories, and only then conditionally removes the original parking ref.
Restart repeats this operation safely, including when ref removal failed. Source
and destination collisions preserve both copies. There is no automatic expiry.

To remove a retained recovery deliberately, first export/verify any bytes you wish
to keep and finish pending recovery. With Gitcraft and other Git writers stopped,
verify the archive's id/snapshot and both refs. Remove the original parked ref if
still present only with its expected snapshot, then remove the recovery ref with
`git update-ref -d refs/gitcraft/parked-recovery/<id> <snapshot>`, then delete only
that id's recovery directory. A failed conditional ref deletion means stop and
investigate. Interruption leaves either a discoverable archive (which may recreate
its pin on reload) or an already explicitly discarded recovery; repeat inspection
before continuing. Never delete a different ref or use recursive wildcard cleanup.

## Evidence and limits

Run the isolated safe harness with:

```
RUSTFLAGS='--cfg recovery_recording' cargo test --locked \
  --manifest-path src/resolver/park/checks/Cargo.toml -- --nocapture
```

It compiles the production parking modules against fake Git boundaries, performs
actual file/copy/rename/sync operations in owned temporary directories, injects
ordinary errors and abrupt control-flow stops after actual production effect boundaries, and invokes production park,
bring_back, drop_to_branch, list/restart and copy resumption. It checks original
raw binary/CRLF, index and metadata bytes or a discoverable byte-exact archive,
ignored-file preservation, repeated discovery and drop, edit refusal, incomplete
legacy receipts and unknown versions. Effects are recorded where they execute;
these tests do not infer behavior from a parallel phase model. Existing synthetic
receipt tests remain supplementary and were not run as application integration tests.

CI runs it on Linux and native Windows (job `recovery recording`, part of `CI result`);
`python3 ci/check.py --recovery` runs it locally. Its fixtures live in the temp directory,
and each boundary sweep flushes tens of thousands of real files and directories. CI points
TEMP/TMP at the runner's temp directory: on Windows runners that is the local D: disk,
while the default %TEMP% is on C:, the network-backed OS disk, where every flush waits on
remote storage and the sweeps outlast the job's deadline.

The abrupt recording mode panics past production error handlers, so explicit
failure cleanup cannot mask the recorded stop. Rust RAII still releases handles
(including archive locks). Real process termination is covered separately
(`checks/kill.rs`, `checks/kill_cases.rs`): the test binary re-executes itself as an owned
child that runs production park, bring_back or drop and calls `std::process::abort` at one
boundary of each audited transition (38 boundaries; no unwinding, destructors or explicit
unlock). The parent waits for that child handle only (no signals, no PID search), then
restarts through production list, bring_back, drop_to_branch and forget. It asserts exact
bytes of tracked, untracked and ignored files, index and merge metadata (live, or in a
discoverable archive), that an index lock left by the child is never adopted or removed,
that replaying recovery changes no byte under the fixture, that a foreign recovery
destination is refused with both copies kept, and that a damaged journal keeps the archive
discoverable with an error naming the receipt. `checks/kill_forget.rs` kills a refused
park at each step of forgetting what it kept (folder renamed to a `.forgetting-<id>`
tombstone, `parked/` flushed, ref deleted, tombstone removed): restart lists the archive
whole, or nothing, and its first listing finishes the forget. `checks/kill_record.rs` kills
the creation of the agent run record's folder (`gitcraft/resolver/<id>`, which is flushed
with every ancestor before the record's first receipt): restart finds it, and making it
reachable again changes no byte. After a kill while archiving, listing changes no byte of
the incomplete reservation or its ref: only `forget` removes them, on the user's request.
After a drop, every branch it made names its archive in its description, which is written
before the branch is created and before the archive moves. Git is still the recording fake and the
kill lands only at effect boundaries, never inside a syscall; this is process-kill
evidence, not power-loss evidence.
Directory flushes run on Unix (`fsync` of a read-only descriptor) and on Windows
(`FlushFileBuffers` on a directory handle with `FILE_ADD_FILE`, or else
`FILE_ADD_SUBDIRECTORY`, access; a read-only handle is refused), via `src/dir_sync.rs`.
If another process holds the directory without write sharing, its open is retried 5 times
(about 0.2 s); access denial is never retried. A filesystem that opens a directory but does
not implement its flush (error 1, 50, 87 or 120; observed as error 1 on SMB shares and
`\\wsl$`) is skipped with a diagnostic note. Directory durability there rests on the server.
Any other flush failure, including a refused flush after a successful open, fails the
operation and keeps the archive. Climbing ancestors on Windows stops at the first one that
cannot be opened for flushing: this process may not add entries to it (e.g. `C:\Users`),
or another process holds it without write sharing (seen on `%LOCALAPPDATA%`). A held
folder of gitcraft's own store (`gitcraft/` and below, and the Git directory holding it) is
the exception: it holds an entry gitcraft created, so its open is retried like the
directory's own, and if another process still holds it the operation fails with its path
and keeps the archive. An archive directory itself is never skipped. A live worktree directory that this process may
not add entries to is not flushed on Windows, because neither the restore nor Git could have
written there, and its parent still is. Renames do not request write-through:
`MOVEFILE_WRITE_THROUGH` only affects cross-volume copy moves and all renames here stay on
one volume, so NTFS's logged rename plus the following directory flushes is what is relied
on. Flush success is observed on NTFS; its on-disk effect and real power loss are
unvalidated. Git's default `core.fsync` does not harden loose objects or refs. So before a ref
pins a snapshot, everything it needs that is still loose is packed (Git flushes packs), and the
ref is written with `core.fsync=committed,reference` and flushed with its folders. Bring back
and Drop check that Git still has what they read of the snapshot before they write anything.
If it does not (an archive made by an older version, after a power cut), they refuse and name the
archive: copy the files from its `raw/`, which needs no Git object. A lock file (10 seconds
old or more) or an empty file that a stopped Git left of one of the archive's own refs,
or of the branch a drop makes, is removed; `index.lock` never is. `ci/power_cut.py` simulates
power cuts on ext4, XFS and btrfs with real Git. Durability also depends on the device honoring flushes. See
[park/DURABILITY-AUDIT.md](park/DURABILITY-AUDIT.md) for each transition's crash points. Raw restore publication reserves a private temporary directory beside each live
file, writes and syncs the raw bytes there, rechecks the target, and renames on
that destination filesystem. Both affected directories are synced. Archive
movement stays within the common Git directory. Interrupted staging directories
are left intact and never adopted or overwritten on retry; they can consume
space until explicitly inspected and removed. External Git/editors must be quiescent during
mutations: byte preconditions do not provide an OS-wide transaction or exclude a
concurrent editor between checking and writing. Path/type changes fail closed.
The copy plan stores additional byte images on disk and is not space bounded.

Existing agent cleanup/ownership protections are unchanged.

