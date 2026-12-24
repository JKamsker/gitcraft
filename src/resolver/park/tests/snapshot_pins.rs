//! Gap G7 with real Git: what a snapshot needs is in a pack when putting aside returns, a
//! snapshot Git lost is refused before any write, and a ref a power cut left empty or took is
//! written again. Losses are made by hand here; `power_cut` has them happen.
use super::*;

/// Each file under the repository's `objects/`, but for its packs: `loose`, else only those.
fn objects(repo: &Repo, loose: bool) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let root = repo.path().join(".git/objects");
    for dir in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let dir = dir.map_err(|e| e.to_string())?;
        let name = dir.file_name();
        let wanted = if loose {
            name.len() == 2
        } else {
            name == "pack"
        };
        if !wanted {
            continue;
        }
        for file in std::fs::read_dir(dir.path()).map_err(|e| e.to_string())? {
            found.push(file.map_err(|e| e.to_string())?.path());
        }
    }
    Ok(found)
}

/// Git's objects are read-only: made writable to be emptied or removed, as Windows needs.
#[allow(clippy::permissions_set_readonly_false)] // Fixture files of this test's own.
fn writable(path: &Path) -> Result<(), String> {
    let mut permissions = std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(path, permissions).map_err(|e| e.to_string())
}

fn remove_all(files: Vec<PathBuf>) -> Result<(), String> {
    for file in files {
        writable(&file)?;
        std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}

/// The loose file of `rev`'s object.
fn loose(repo: &Repo, rev: &str) -> Result<PathBuf, String> {
    let id = repo.rev(rev)?;
    let (dir, file) = id.split_at(2);
    Ok(repo.path().join(".git/objects").join(dir).join(file))
}

/// A put-aside as a version without the pack left it: its objects loose, in no pack.
fn unpacked(name: &str, id: &str) -> Result<(Repo, Parked, Vec<String>), String> {
    let repo = mid_merge(name)?;
    let before = state(&repo)?;
    let parked = park(repo.path(), id, &["a.txt".to_owned()])?;
    remove_all(objects(&repo, false)?)?;
    pins::intact(repo.path(), &parked.snapshot)?;
    Ok((repo, parked, before))
}

#[test]
fn a_put_aside_survives_the_loss_of_every_loose_object() -> Result<(), String> {
    let repo = mid_merge("park-pins-packed")?;
    // Staged by the user moments ago, so written by Git before, and never flushed.
    let staged = loose(&repo, ":b.txt")?;
    assert!(staged.is_file());
    let before = state(&repo)?;
    let parked = park(repo.path(), "k1", &["a.txt".to_owned()])?;
    remove_all(objects(&repo, true)?)?;
    pins::intact(repo.path(), &parked.snapshot)?;
    assert_eq!(list(repo.path())?, vec![parked.clone()]);
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    // Each side of the conflicts, the base's too, resolved ones included, and Git's own merge.
    for which in ["-u", "--resolve-undo"] {
        let listed = repo.git(&["ls-files", which])?;
        assert!(listed.lines().count() >= 3, "{which}: {listed}");
        for id in listed.lines().filter_map(|l| l.split(' ').nth(1)) {
            repo.git(&["cat-file", "blob", id])?;
        }
    }
    repo.git(&["cat-file", "blob", "AUTO_MERGE:a.txt"])?;
    let branch = drop_to_branch(repo.path(), &parked)?;
    let kept = repo.git(&["show", &format!("{branch}:b.txt")])?;
    assert_eq!(kept, "b by hand\n");
    Ok(())
}

#[test]
fn everything_packed_already_needs_no_other_pack() -> Result<(), String> {
    let repo = mid_merge("park-pins-once")?;
    let parked = park(repo.path(), "k2", &["a.txt".to_owned()])?;
    let packs = objects(&repo, false)?.len();
    assert!(packs > 0);
    bring_back(repo.path(), &parked)?;
    drop_to_branch(repo.path(), &parked)?;
    assert_eq!(objects(&repo, false)?.len(), packs);
    Ok(())
}

/// The commit, one brought in, a folder or a file's object, emptied (as ext4 leaves a file
/// never flushed) or gone: nothing is written, the archive is named, and it goes on once the object is back.
#[test]
fn a_damaged_snapshot_is_refused_before_any_write() -> Result<(), String> {
    let (repo, parked, before) = unpacked("park-pins-damaged", "k3")?;
    let dir = folder(repo.path(), &parked.id)?;
    let cleared = state(&repo)?;
    for rev in ["", "^2", "^{tree}", ":a.txt", ":notes.txt"] {
        let object = loose(&repo, &format!("{}{rev}", parked.snapshot))?;
        let bytes = std::fs::read(&object).map_err(|e| e.to_string())?;
        for gone in [false, true] {
            writable(&object)?;
            if gone {
                std::fs::remove_file(&object).map_err(|e| e.to_string())?;
            } else {
                std::fs::write(&object, b"").map_err(|e| e.to_string())?;
            }
            for refused in [
                bring_back(repo.path(), &parked),
                drop_to_branch(repo.path(), &parked).map(|_| ()),
            ] {
                assert!(
                    refused
                        .as_ref()
                        .is_err_and(|e| e.contains("nothing was changed")
                            && e.contains(&dir.display().to_string())),
                    "{rev} {gone}: {refused:?}"
                );
            }
            assert_eq!(list(repo.path())?, vec![parked.clone()]);
            assert_eq!(journal::latest(&dir)?, Some(journal::Phase::Parked));
            assert_eq!(state(&repo)?, cleared);
            assert!(repo.git(&["branch", "--list", "parked/*"])?.is_empty());
            std::fs::write(&object, &bytes).map_err(|e| e.to_string())?;
        }
    }
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    Ok(())
}

/// Git's garbage collection doesn't know the kept index, so it may remove a conflict's base
/// that is in no commit, and the tree of its own merge: the rest is brought back all the same.
/// Git doesn't flush the index it writes while a merge is brought back: a power cut can leave
/// it cut short, and every git that reads it then fails.
#[test]
fn a_torn_index_does_not_stop_a_drop() -> Result<(), String> {
    let repo = mid_merge("park-torn-index")?;
    let parked = park(repo.path(), "t1", &["a.txt".to_owned()])?;
    let index = git_dir(repo.path())?.join("index");
    std::fs::write(&index, b"DIRC").map_err(|e| e.to_string())?;
    assert!(repo.git(&["ls-files"]).is_err());
    let branch = drop_to_branch(repo.path(), &parked)?;
    let tip = repo.git(&["rev-parse", &format!("refs/heads/{branch}")])?;
    assert_eq!(tip.trim(), parked.snapshot);
    Ok(())
}

#[test]
fn a_version_only_the_index_names_is_no_reason_to_refuse() -> Result<(), String> {
    let (repo, parked, before) = unpacked("park-pins-base", "k8")?;
    let kept = folder(repo.path(), &parked.id)?.join("AUTO_MERGE");
    let tree = std::fs::read_to_string(&kept).map_err(|e| e.to_string())?;
    let base = format!("{}~2:a.txt", parked.snapshot);
    remove_all(vec![loose(&repo, tree.trim())?, loose(&repo, &base)?])?;
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    drop_to_branch(repo.path(), &parked)?;
    Ok(())
}

/// A ref left empty can be neither written nor deleted by Git ("reference broken").
#[test]
fn an_empty_or_lost_ref_is_written_again() -> Result<(), String> {
    let (repo, parked, before) = unpacked("park-pins-ref", "k4")?;
    let file = repo.path().join(".git").join(parked.ref_name());
    for torn in [Some(&b""[..]), Some(&[0; 41][..]), None] {
        match torn {
            Some(bytes) => std::fs::write(&file, bytes),
            None => std::fs::remove_file(&file),
        }
        .map_err(|e| e.to_string())?;
        assert_eq!(list(repo.path())?, vec![parked.clone()]);
        assert_eq!(repo.rev(&parked.ref_name())?, parked.snapshot);
    }
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    // The recovery ref of a finished one too, which listing makes sure of.
    let recovery = format!("refs/gitcraft/parked-recovery/{}", parked.id);
    std::fs::write(repo.path().join(".git").join(&recovery), b"").map_err(|e| e.to_string())?;
    assert_eq!(list(repo.path())?, vec![parked.clone()]);
    assert_eq!(repo.rev(&recovery)?, parked.snapshot);
    // Forgetting an incomplete one whose ref is empty leaves neither.
    let dir = folder(repo.path(), "k5")?;
    reserve(&dir)?;
    journal::record(&dir, journal::Phase::Archiving)?;
    let torn = repo.path().join(".git/refs/gitcraft/parked/k5");
    std::fs::create_dir_all(torn.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
    std::fs::write(&torn, b"").map_err(|e| e.to_string())?;
    forget(repo.path(), "k5")?;
    assert!(!torn.exists() && !dir.exists());
    assert_eq!(list_all(repo.path())?, (vec![parked], Vec::new()));
    Ok(())
}

/// A lock file of its ref that a stopped Git left is removed once no Git can hold it any more;
/// a fresh one is respected.
#[test]
fn an_old_lock_of_its_own_ref_does_not_stop_recovery() -> Result<(), String> {
    let repo = mid_merge("park-pins-lock")?;
    let before = state(&repo)?;
    let parked = park(repo.path(), "k7", &["a.txt".to_owned()])?;
    let recovery = format!("refs/gitcraft/parked-recovery/{}", parked.id);
    let lock = repo.path().join(".git").join(format!("{recovery}.lock"));
    std::fs::create_dir_all(lock.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
    std::fs::write(&lock, b"").map_err(|e| e.to_string())?;
    // Fresh however long the calls until it is looked at take.
    dated(&lock, std::time::SystemTime::now() + HOUR)?;
    let refused = bring_back(repo.path(), &parked);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains(".lock")),
        "{refused:?}"
    );
    assert!(lock.is_file(), "maybe a running Git's");
    age(&lock)?;
    assert_eq!(list(repo.path())?, vec![parked.clone()]);
    assert!(!lock.exists());
    assert_eq!(repo.rev(&recovery)?, parked.snapshot);
    assert_eq!(state(&repo)?, before);
    Ok(())
}

const HOUR: std::time::Duration = std::time::Duration::from_secs(3600);

/// Makes `file` an hour old.
pub(super) fn age(file: &Path) -> Result<(), String> {
    dated(file, std::time::SystemTime::now() - HOUR)
}

fn dated(file: &Path, at: std::time::SystemTime) -> Result<(), String> {
    std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|f| f.set_modified(at))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// What the user had changed before a merge with `--autostash` is in no commit of the
/// snapshot's: only the archive's `MERGE_AUTOSTASH` names it.
#[test]
fn the_changes_a_merge_stashed_are_packed_too() -> Result<(), String> {
    let repo = mid_merge("park-pins-autostash")?;
    repo.git(&["reset", "-q", "--hard"])?;
    write(repo.path(), "notes.txt", "mine from before\n")?;
    assert!(repo.git(&["merge", "-q", "--autostash", "side"]).is_err());
    let stash = read(&repo.path().join(".git"), "MERGE_AUTOSTASH").ok_or("nothing stashed")?;
    let parked = park(repo.path(), "k10", &["a.txt".to_owned()])?;
    assert!(parked.state_files.iter().any(|f| f == "MERGE_AUTOSTASH"));
    remove_all(objects(&repo, true)?)?;
    pins::intact(repo.path(), stash.trim())?;
    let kept = repo.git(&["show", &format!("{}:notes.txt", stash.trim())])?;
    assert_eq!(kept, "mine from before\n");
    Ok(())
}

/// The reset writes a file again when only its times changed: flushed with the rest.
#[test]
fn a_file_the_reset_only_wrote_again_is_flushed() -> Result<(), String> {
    let flushes = |name: &str, touched: bool| -> Result<usize, String> {
        let repo = mid_merge(name)?;
        repo.git(&["reset", "-q", "--hard"])?;
        repo.commit("other", &[("other.txt", Some("other\n"))])?;
        // All the merge leaves alone, or the fixture's own writes would count.
        age(&repo.path().join("other.txt"))?;
        age(&repo.path().join("notes.txt"))?;
        assert!(repo.git(&["merge", "-q", "side"]).is_err());
        repo.git(&["update-index", "-q", "--refresh"]).ok();
        if touched {
            write(repo.path(), "other.txt", "other\n")?;
        }
        effects::TRACE.with(|t| t.borrow_mut().0.clear());
        park(repo.path(), "k11", &["a.txt".to_owned()])?;
        let labels = effects::TRACE.with(|t| t.borrow().0.clone());
        let reset = labels.iter().position(|l| l.starts_with("git:reset"));
        let end = labels.iter().position(|l| l == "cleared-worktree-synced");
        let flushed = &labels[reset.ok_or("no reset")?..end.ok_or("not flushed")?];
        Ok(flushed.iter().filter(|l| *l == "file-synced").count())
    };
    let without = flushes("park-pins-untouched", false)?;
    assert_eq!(flushes("park-pins-touched", true)?, without + 1);
    Ok(())
}

/// A repository whose refs are in a reftable has no file for a ref. The tables flushed are the
/// common ones, in a linked worktree too, whose own hold only its `HEAD` and the like.
#[test]
fn refs_in_a_reftable_are_pinned_too() -> Result<(), String> {
    let repo = mid_merge("park-pins-reftable")?;
    let before = state(&repo)?;
    repo.git(&["merge", "--abort"]).ok();
    if repo
        .git(&["refs", "migrate", "--ref-format=reftable"])
        .is_err()
    {
        assert!(std::env::var_os("CI").is_none(), "CI's git has reftables");
        eprintln!("this git can't migrate to a reftable: not checked");
        return Ok(());
    }
    let linked = repo.path().join(".git/linked");
    let at = linked.to_str().ok_or("not Unicode")?;
    repo.git(&["worktree", "add", "-q", "-b", "linked", at, "main"])?;
    let common = repo.path().join(".git/reftable");
    for (path, id) in [(repo.path(), "k6"), (&linked, "k9")] {
        let git = |args: &[&str]| crate::git::run(Some(path), args);
        assert!(git(&["merge", "-q", "side"]).is_err());
        write(path, "b.txt", "b by hand\n")?;
        git(&["add", "b.txt"])?;
        write(path, "notes.txt", "notes, changed meanwhile\n")?;
        let tables = pins::tables(path)?.ok_or("no tables")?;
        assert!(tables.join("tables.list").is_file());
        assert_eq!(
            tables.canonicalize().map_err(|e| e.to_string())?,
            common.canonicalize().map_err(|e| e.to_string())?
        );
        effects::TRACE.with(|t| t.borrow_mut().0.clear());
        let parked = park(path, id, &["a.txt".to_owned()])?;
        let flushed = format!("tables-synced:{}", parked.ref_name());
        assert!(effects::TRACE.with(|t| t.borrow().0.contains(&flushed)));
        assert_eq!(repo.rev(&parked.ref_name())?, parked.snapshot);
        bring_back(path, &parked)?;
        if path == repo.path() {
            assert_eq!(state(&repo)?, before);
        }
        drop_to_branch(path, &parked)?;
    }
    Ok(())
}
