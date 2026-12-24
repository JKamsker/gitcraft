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

/// The folder of the tables holding every branch and pin, if this repository keeps its refs in
/// a reftable: the common one. A linked worktree's own holds only its `HEAD` and the like.
pub(super) fn tables(repo: &Path) -> Result<Option<PathBuf>, String> {
    let common = run(repo, &["rev-parse", "--git-common-dir"])?;
    let tables = repo.join(trimmed(common)).join("reftable");
    Ok(tables.is_dir().then_some(tables))
}

/// Flushes the file Git keeps `name` in, and its entry. A repository with a reftable has no
/// file for a ref: Git flushed the tables ([`FLUSHED`]), so only their folder is left.
pub(super) fn flush(repo: &Path, name: &str) -> Result<(), String> {
    let path = located(repo, name)?;
    if path.is_file() {
        journal::sync_file(&path)?;
    } else if let Some(tables) = tables(repo)? {
        return journal::sync_dir(&tables);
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

/// The snapshot's commit and its parents: the commit checked out, the one brought in, what was
/// staged. Fails when the snapshot itself is gone.
fn commits(repo: &Path, snapshot: &str) -> Result<Vec<String>, String> {
    let parents = run(repo, &["rev-parse", &format!("{snapshot}^@")])?;
    let snapshot = std::iter::once(snapshot);
    Ok(snapshot.chain(parents.lines()).map(str::to_owned).collect())
}

/// What the archive in `dir` names of Git's objects that its commits may not hold: the
/// versions of each conflicted file, those resolved since included (a base Git made up from
/// several is in no commit), and the tree of Git's own merge. Its ref doesn't keep them, so
/// garbage collection may remove them in time: they are kept safe while they are there, and
/// nothing is refused for their loss.
fn named(repo: &Path, dir: &Path) -> Result<Vec<String>, String> {
    let index = dir.join("index");
    let index = index.to_str();
    let index = index.ok_or("The repository's path isn't Unicode")?;
    let mut ids = Vec::new();
    for which in ["-u", "--resolve-undo"] {
        // `<mode> <id> <stage>\t<path>`
        let listed = git::run_with_index(repo, index, &["ls-files", which])?;
        let of_files = listed.lines().filter_map(|l| l.split(' ').nth(1));
        ids.extend(of_files.map(str::to_owned));
    }
    if let Ok(tree) = std::fs::read_to_string(dir.join("AUTO_MERGE")) {
        ids.push(tree.trim().to_owned());
    }
    ids.sort_unstable();
    ids.dedup();
    let lost = gone(repo, &ids)?;
    ids.retain(|id| !lost.contains(id));
    Ok(ids)
}

/// Every object of `roots` (without the commits before them), one a line, its id first.
fn reachable(repo: &Path, missing: &str, roots: &[String]) -> Result<String, String> {
    let list = ["rev-list", "--objects", "--no-walk", missing];
    let roots = roots.iter().map(String::as_str);
    run(repo, &list.into_iter().chain(roots).collect::<Vec<_>>())
}

/// Those of `ids` whose object is gone, or has no readable header (left empty or zeroed).
fn gone(repo: &Path, ids: &[String]) -> Result<Vec<String>, String> {
    let call = git::Call {
        stdin: Some(
            ids.iter()
                .flat_map(|id| [id, "\n"])
                .collect::<String>()
                .into_bytes(),
        ),
        ..git::Call::default()
    };
    let found = git::run_call(Some(repo), &["cat-file", "--batch-check"], call)?;
    let found = String::from_utf8_lossy(&found);
    let missing = found.lines().filter_map(|l| l.strip_suffix(" missing"));
    Ok(missing.map(str::to_owned).collect())
}

/// Packs what is loose of the snapshot and of all else the archive in `dir` names. Nothing is
/// written when all of it is packed already.
fn pack(repo: &Path, snapshot: &str, dir: &Path) -> Result<(), String> {
    let mut roots = commits(repo, snapshot)?;
    roots.extend(named(repo, dir)?);
    let objects = reachable(repo, "--missing=allow-any", &roots)?;
    let call = git::Call {
        stdin: Some(objects.into_bytes()),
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

/// Points the new ref `reference` at `snapshot`, that of the archive in `dir`: it, and all
/// the archive needs of Git, is durable once this returns.
pub(super) fn pin(repo: &Path, reference: &str, snapshot: &str, dir: &Path) -> Result<(), String> {
    pack(repo, snapshot, dir)?;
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
pub(super) fn repin(repo: &Path, parked: &Parked, dir: &Path) {
    let reference = parked.ref_name();
    if run(repo, &["rev-parse", "-q", "--verify", &reference]).is_err()
        && let Err(e) = pin(repo, &reference, &parked.snapshot, dir)
    {
        effects::note(&format!("{reference} not pinned again: {e}"));
    }
}

/// Whether Git still has all of `snapshot` and of its parents: each commit and folder is read,
/// and each file's object is there with a readable header. What a partial clone never fetched
/// is no loss.
pub(super) fn intact(repo: &Path, snapshot: &str) -> Result<(), String> {
    // The commits by name too: Git leaves one that is gone out of the list, saying nothing.
    let mut ids = commits(repo, snapshot)?;
    let listed = reachable(repo, "--missing=allow-promisor", &ids)?;
    let objects = listed.lines().filter_map(|l| l.split(' ').next());
    ids.extend(objects.map(str::to_owned));
    match gone(repo, &ids)?.first() {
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
