//! The Git side of an archive made durable (gap G7 of `DURABILITY-AUDIT.md`). Git by default
//! flushes only pack files: a loose object or a ref it just wrote can be missing or empty
//! after a power cut, while the archive's own files are whole. So before a ref pins a
//! snapshot, everything the snapshot needs that is still loose goes into a pack, which Git
//! flushes; then the ref is written with Git told to flush it; then the folders holding both
//! are flushed here, which Git never does.
//!
//! Loose objects are packed rather than flushed one by one because most of them are not this
//! put-aside's: what the user staged, and the commits merged, may have been written unflushed
//! moments before. Git never writes an object again that it has already, so `core.fsync`
//! alone would leave those as they are; and on Windows they are read-only, so they can't be
//! opened for flushing. Git reads a packed object before a loose one of the same id, so a
//! torn loose copy does no harm either.
use super::*;

/// The settings a ref or a pack is written with, whatever the user's own say: both flushed,
/// really (`writeout-only` is not). A Git before 2.36 knows neither and always flushes packs;
/// a ref's file is flushed here too, in [`flush`].
const FLUSHED: [&str; 4] = [
    "-c",
    "core.fsync=committed,reference",
    "-c",
    "core.fsyncMethod=fsync",
];

/// Runs git with [`FLUSHED`]; recorded under the command's own name.
fn run_flushed(repo: &Path, args: &[&str]) -> Result<(), String> {
    git::run(Some(repo), &[&FLUSHED[..], args].concat())?;
    effects::boundary(&format!("git:{}", args.join(" ")))
}

/// Where `name` (a ref, `config`, `objects/pack`) is on disk, linked worktrees included.
fn located(repo: &Path, name: &str) -> Result<PathBuf, String> {
    run(repo, &["rev-parse", "--git-path", name]).map(|p| repo.join(trimmed(p)))
}

/// Flushes the entry `path` has in its folder, and each folder's above it up to the Git
/// directory, `name` being its path in there. One Git has removed (empty) has none.
fn flush_entries(path: &Path, name: &str) -> Result<(), String> {
    for dir in path.ancestors().skip(1).take(name.split('/').count()) {
        if dir.is_dir() {
            journal::sync_dir(dir)?;
        }
    }
    Ok(())
}

/// Flushes the file Git keeps `name` in, and its entry. A repository with a reftable has no
/// file for a ref: Git flushed the tables ([`FLUSHED`]), so only their folder is left.
pub(super) fn flush(repo: &Path, name: &str) -> Result<(), String> {
    let path = located(repo, name)?;
    if path.is_file() {
        journal::sync_file(&path)?;
    } else {
        let tables = located(repo, "reftable")?;
        if tables.is_dir() {
            return journal::sync_dir(&tables);
        }
    }
    flush_entries(&path, name)
}

/// How old a ref's lock file is at least when no Git can still be holding it: writing one ref
/// takes far less.
const STALE: std::time::Duration = std::time::Duration::from_secs(10);

/// Removes what a power cut (or a kill of Git) can leave of writing `reference`, either of
/// which has Git refuse to write or delete it from then on: its file empty or all zeros,
/// which says nothing that is lost, and an old lock file. Only for a ref nothing but this
/// archive's owner writes, always at the one snapshot, so no other write can be cut short.
fn clear_left_over(repo: &Path, reference: &str) -> Result<(), String> {
    let path = located(repo, reference)?;
    let remove = |path: &Path| {
        std::fs::remove_file(path).map_err(|e| format!("remove {}: {e}", path.display()))
    };
    if std::fs::read(&path).is_ok_and(|bytes| bytes.iter().all(|b| *b == 0)) {
        remove(&path)?;
    }
    let lock = located(repo, &format!("{reference}.lock"))?;
    let modified = std::fs::metadata(&lock).and_then(|m| m.modified());
    if modified.is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= STALE)) {
        remove(&lock)?;
    }
    Ok(())
}

/// Packs what is loose of `snapshot`: its commit, those of its parents (the commit checked
/// out, the one brought in, what was staged), and the files of each. Nothing is written when
/// all of it is packed already.
fn pack(repo: &Path, snapshot: &str) -> Result<(), String> {
    let parents = format!("{snapshot}^@");
    let list = [
        "rev-list",
        "--objects",
        "--no-walk",
        "--missing=allow-any",
        snapshot,
        &parents,
    ];
    let call = git::Call {
        stdin: Some(run(repo, &list)?.into_bytes()),
        ..git::Call::default()
    };
    // Git adds `-<hash>.pack` to it.
    let base = located(repo, "objects/pack/pack")?;
    let name = base.to_str().ok_or("The repository's path isn't Unicode")?;
    let args = ["pack-objects", "-q", "--incremental", "--non-empty", name];
    git::run_call(Some(repo), &[&FLUSHED[..], &args].concat(), call)
        .map_err(|e| format!("couldn't pack the snapshot: {e}"))?;
    flush_entries(&base, "objects/pack/pack")?;
    effects::boundary("snapshot-packed")
}

/// Points the new ref `reference` at `snapshot`, both durable once this returns.
pub(super) fn pin(repo: &Path, reference: &str, snapshot: &str) -> Result<(), String> {
    pack(repo, snapshot)?;
    clear_left_over(repo, reference)?;
    run_flushed(repo, &["update-ref", reference, snapshot, ""])?;
    flush(repo, reference)?;
    effects::boundary("snapshot-pinned")
}

/// Deletes `reference`, if it is there (and, when `at` is given, still at that commit),
/// durably: it doesn't come back once what named it is gone too.
pub(super) fn unpin(repo: &Path, reference: &str, at: Option<&str>) -> Result<(), String> {
    clear_left_over(repo, reference)?;
    let delete = ["update-ref", "-d", reference];
    run_flushed(repo, &delete.into_iter().chain(at).collect::<Vec<_>>())?;
    flush(repo, reference)
}

/// Pins `parked` again when its ref is gone (one written by a version that didn't flush it):
/// without it, Git's garbage collection would remove the snapshot. A snapshot that is gone
/// too is noted; [`check`] says so when it is needed.
pub(super) fn repin(repo: &Path, parked: &Parked) {
    let reference = parked.ref_name();
    if run(repo, &["rev-parse", "-q", "--verify", &reference]).is_err()
        && let Err(e) = pin(repo, &reference, &parked.snapshot)
    {
        effects::note(&format!("{reference} not pinned again: {e}"));
    }
}

/// Whether Git can still read all of `snapshot`: its commit and folders, and that each file's
/// object is there with a readable header (one left empty or zeroed has none). What a partial
/// clone never fetched is no loss.
pub(super) fn intact(repo: &Path, snapshot: &str) -> Result<(), String> {
    let list = [
        "rev-list",
        "--objects",
        "--no-walk",
        "--missing=allow-promisor",
        snapshot,
    ];
    let listed = run(repo, &list)?;
    // The snapshot by name too: Git leaves a commit that is gone out of the list, saying
    // nothing.
    let ids: String = std::iter::once(snapshot)
        .chain(listed.lines().filter_map(|l| l.split(' ').next()))
        .map(|id| format!("{id}\n"))
        .collect();
    let call = git::Call {
        stdin: Some(ids.into_bytes()),
        ..git::Call::default()
    };
    let found = git::run_call(Some(repo), &["cat-file", "--batch-check"], call)?;
    match String::from_utf8_lossy(&found)
        .lines()
        .find_map(|l| l.strip_suffix(" missing"))
    {
        Some(id) => Err(format!("object {id} is missing or damaged")),
        None => Ok(()),
    }
}

/// Before anything is written from `parked`'s snapshot: Git still has it whole. If not, what
/// is kept in `dir` needs no object of Git's, and is where to go on by hand.
pub(super) fn check(repo: &Path, parked: &Parked, dir: &Path) -> Result<(), String> {
    intact(repo, &parked.snapshot).map_err(|e| {
        format!(
            "Git no longer has all of the snapshot of this {} ({e}), so nothing was changed. Its \
             files as they were (raw), index and merge state are kept at {}: copy them from there",
            parked.operation,
            dir.display()
        )
    })
}
