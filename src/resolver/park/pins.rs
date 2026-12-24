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
    effects::boundary(&format!("entries-synced:{name}"))
}

/// The folders of the tables, if this repository keeps its refs in a reftable: the common one,
/// with every branch and pin, and a linked worktree's own, with its `HEAD` and the like.
pub(super) fn tables(repo: &Path) -> Result<Vec<PathBuf>, String> {
    let common = run(repo, &["rev-parse", "--git-common-dir"])?;
    let mut dirs = vec![repo.join(trimmed(common)).join("reftable")];
    let own = git_dir(repo)?.join("reftable");
    if own.is_dir() && own.canonicalize().ok() != dirs[0].canonicalize().ok() {
        dirs.push(own);
    }
    dirs.retain(|d| d.is_dir());
    Ok(dirs)
}

/// Flushes `tables` whole. Told to flush references, Git flushes a table before it has written
/// the last of it, and one it merges out of several (any command that writes a ref may) not at
/// all, then deletes the flushed ones: every branch is lost with it.
pub(super) fn flush_tables(tables: &[PathBuf]) -> Result<(), String> {
    for dir in tables {
        // A Git running meanwhile may replace some: looked at again.
        let mut tries = 0;
        while let Err(e) = flush_files(dir) {
            tries += 1;
            if tries == 3 {
                return Err(e);
            }
        }
        journal::sync_dir(dir)?;
    }
    Ok(())
}

fn flush_files(dir: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|e| e != "lock") {
            journal::sync_file(&path)?;
        }
    }
    effects::boundary("reftable-synced")
}

/// Flushes the `HEAD` in `gd` that a checkout wrote: left empty by a power cut, there'd be no
/// repository. One that is a link (`core.preferSymlinkRefs`) has no bytes of its own.
pub(super) fn flush_head(repo: &Path, gd: &Path) -> Result<(), String> {
    let head = gd.join("HEAD");
    if !std::fs::symlink_metadata(&head).is_ok_and(|m| m.is_symlink()) {
        journal::sync_file(&head)?;
    }
    flush_tables(&tables(repo)?)?;
    effects::boundary("head-synced")
}

/// Flushes the file Git keeps `name` in, and its entry. A ref without a file of its own is in
/// `packed-refs`, or was deleted from it: Git before 2.36 doesn't flush what it writes there,
/// and flushing only the entry could leave every packed branch in an empty file. A repository
/// with a reftable has neither, but tables.
pub(super) fn flush(repo: &Path, name: &str) -> Result<(), String> {
    let path = located(repo, name)?;
    if path.is_file() {
        journal::sync_file(&path)?;
    } else {
        let tables = tables(repo)?;
        if !tables.is_empty() {
            flush_tables(&tables)?;
            return effects::boundary(&format!("tables-synced:{name}"));
        }
        let packed = located(repo, "packed-refs")?;
        if packed.is_file() {
            journal::sync_file(&packed)?;
        }
    }
    flush_entries(&path, name)
}

/// [`flush`] of what nothing of the archive relies on: a failure is noted.
pub(super) fn flush_noted(repo: &Path, name: &str) {
    if let Err(e) = flush(repo, name) {
        effects::note(&format!("{name} not flushed: {e}"));
    }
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

/// Runs git with `lines` as its input. What a partial clone left out isn't fetched, as with
/// every git that reads.
fn local(repo: &Path, args: &[&str], lines: &[String]) -> Result<String, String> {
    let call = git::Call {
        stdin: Some((lines.join("\n") + "\n").into_bytes()),
        ..git::Call::default()
    };
    let said = git::run_call(Some(repo), args, call)?;
    Ok(String::from_utf8_lossy(&said).into_owned())
}

/// What the archive in `dir` names of Git's objects that its commits may not hold: the
/// versions of each conflicted file, those resolved since included (a base Git made up from
/// several is in no commit), the tree of Git's own merge, and what the user had changed before
/// a merge with `--autostash`. Its ref doesn't keep them, so garbage collection may remove
/// them in time: they are kept safe while they are there, and nothing is refused for their
/// loss.
fn named(repo: &Path, dir: &Path) -> Result<Vec<String>, String> {
    let index = dir.join("index");
    let index = index.to_str();
    let index = index.ok_or("The repository's path isn't Unicode")?;
    let mut ids = Vec::new();
    for which in ["-u", "--resolve-undo"] {
        // `<mode> <id> <stage>\t<path>`; a submodule's commit isn't in this repository.
        let listed = git::run_with_index(repo, index, &["ls-files", which])?;
        let files = listed.lines().filter(|l| !l.starts_with("160000 "));
        ids.extend(files.filter_map(|l| l.split(' ').nth(1)).map(str::to_owned));
    }
    if let Ok(tree) = std::fs::read_to_string(dir.join("AUTO_MERGE")) {
        ids.push(tree.trim().to_owned());
    }
    if let Ok(stash) = std::fs::read_to_string(dir.join("MERGE_AUTOSTASH")) {
        // With what was staged then, its second parent.
        ids.extend(commits(repo, stash.trim()).unwrap_or_default());
    }
    ids.sort_unstable();
    ids.dedup();
    let lost: std::collections::HashSet<String> = gone(repo, &ids)?.into_iter().collect();
    ids.retain(|id| !lost.contains(id));
    Ok(ids)
}

/// Those of `ids` whose object is gone, or has no readable header (left empty or zeroed).
fn gone(repo: &Path, ids: &[String]) -> Result<Vec<String>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let found = local(repo, &["cat-file", "--batch-check"], ids)?;
    let missing = found.lines().filter_map(|l| l.strip_suffix(" missing"));
    Ok(missing.map(str::to_owned).collect())
}

/// For a pack made while the user waits: no search for similar objects, which takes minutes
/// for large new files, and light compression.
const QUICK: [&str; 4] = ["-c", "pack.window=0", "-c", "pack.compression=1"];

/// Packs what is loose of the snapshot and of all else the archive in `dir` names. Nothing is
/// written when all of it is packed already. An object left empty by a power cut before (an
/// older version flushed none) stops Git: it is left out then, and what the incoming commit
/// alone has too if that isn't enough. [`intact`] says whether anything needed is lost.
fn pack(repo: &Path, snapshot: &str, dir: &Path) -> Result<(), String> {
    let commits = commits(repo, snapshot)?;
    let mut roots = commits.clone();
    match named(repo, dir) {
        Ok(ids) => roots.extend(ids),
        Err(e) => effects::note(&format!("only the snapshot of {snapshot} is packed: {e}")),
    }
    // The snapshot, the commit it goes on, what was staged.
    let own: Vec<String> = [0, 1, 3]
        .iter()
        .filter_map(|n| commits.get(*n).cloned())
        .collect();
    pack_all(repo, &roots, false)
        .or_else(|_| pack_all(repo, &roots, true))
        .or_else(|e| {
            effects::note(&format!("not all of {snapshot} can be packed: {e}"));
            pack_all(repo, &own, true)
        })
        .map_err(|e| format!("couldn't pack the snapshot: {e}"))?;
    let name = "objects/pack/pack";
    flush_entries(&located(repo, name)?, name)?;
    effects::boundary("snapshot-packed")
}

/// Packs what is loose of `roots`, a commit's own files and folders but not the commits before
/// it; without what is [`gone`], if `sound`.
fn pack_all(repo: &Path, roots: &[String], sound: bool) -> Result<(), String> {
    let missing = "--missing=allow-any";
    let list = ["rev-list", "--objects", "--no-walk", missing, "--stdin"];
    // One a line, its id first.
    let objects = local(repo, &list, roots)?;
    let mut objects: Vec<&str> = objects.lines().collect();
    if sound {
        let id = |line: &str| line.split(' ').next().unwrap_or(line).to_owned();
        let ids: Vec<String> = objects.iter().map(|l| id(l)).collect();
        let lost: std::collections::HashSet<String> = gone(repo, &ids)?.into_iter().collect();
        objects.retain(|l| !lost.contains(&id(l)));
    }
    let objects: Vec<String> = objects.into_iter().map(str::to_owned).collect();
    // Git adds `-<hash>.pack` to it.
    let base = located(repo, "objects/pack/pack")?;
    let base = base.to_str().ok_or("The repository's path isn't Unicode")?;
    let args = ["pack-objects", "-q", "--incremental", "--non-empty", base];
    local(repo, &[&FLUSHED[..], &QUICK, &args].concat(), &objects).map(drop)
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

/// Whether Git still has what bringing `snapshot` back or dropping it reads: its commit and
/// each of its parents', every folder of it, of the commit it goes on and of what was staged,
/// and each file that differs in them, its object there with a readable header. The rest of
/// the incoming side isn't read, and a partial clone may never have fetched it.
pub(super) fn intact(repo: &Path, snapshot: &str) -> Result<(), String> {
    let mut ids = commits(repo, snapshot)?;
    let head = ids.get(1).ok_or("the snapshot has no parent")?.clone();
    // The files' commit and what was staged.
    let sides: Vec<String> = [0, 3].iter().filter_map(|n| ids.get(*n).cloned()).collect();
    if let Some(id) = gone(repo, &ids)?.first() {
        return Err(format!("commit {id} is missing or damaged"));
    }
    let (folders, missing) = ("--filter=blob:none", "--missing=allow-promisor");
    let list = [
        "rev-list",
        "--objects",
        "--no-walk",
        folders,
        missing,
        "--stdin",
    ];
    let mut trees = sides.clone();
    trees.push(head.clone());
    local(repo, &list, &trees)?;
    for side in &sides {
        ids.extend(differing(repo, &head, side)?);
    }
    match gone(repo, &ids)?.first() {
        Some(id) => Err(format!("object {id} is missing or damaged")),
        None => Ok(()),
    }
}

/// The objects of the files `side` has otherwise than `head`, or alone.
fn differing(repo: &Path, head: &str, side: &str) -> Result<Vec<String>, String> {
    let args = ["diff-tree", "-r", "-z", "--raw", "--no-renames", head, side];
    // `diff-tree` reads the index, only for the attributes files may have there. A power cut
    // during Bring back can have torn it, and Drop is then the way out: it gets none.
    let none = located(repo, "gitcraft/no-index")?;
    let none = none.to_str().ok_or("The repository's path isn't Unicode")?;
    let listed = git::run_with_index(repo, none, &args)?;
    let mut ids = Vec::new();
    // `:<mode> <mode> <id> <id> <status>`, then the path; a file it doesn't have is mode 0.
    for entry in listed.split('\0').step_by(2) {
        let fields: Vec<&str> = entry.split(' ').collect();
        if let [_, mode, _, id, _] = fields[..]
            && !matches!(mode, "000000" | "160000")
        {
            ids.push(id.to_owned());
        }
    }
    Ok(ids)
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
