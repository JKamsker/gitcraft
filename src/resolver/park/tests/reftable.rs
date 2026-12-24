//! A repository that keeps its refs in a reftable has no file for a ref: the tables are flushed.
use super::*;

/// `mid_merge`, the merge aborted, with its refs in a reftable; `None` if this git can't.
fn in_tables(name: &str) -> Result<Option<Repo>, String> {
    let repo = mid_merge(name)?;
    repo.git(&["merge", "--abort"]).ok();
    repo.git(&["reset", "-q", "--hard"])?;
    let migrate = ["refs", "migrate", "--ref-format=reftable"];
    if repo.git(&migrate).is_err() {
        assert!(std::env::var_os("CI").is_none(), "CI's git has reftables");
        eprintln!("this git can't migrate to a reftable: not checked");
        return Ok(None);
    }
    Ok(Some(repo))
}

/// The labels of `work`, from the last one starting with `from`.
fn since(from: &str, work: impl FnOnce() -> Result<(), String>) -> Result<Vec<String>, String> {
    effects::TRACE.with(|t| t.borrow_mut().0.clear());
    work()?;
    let labels = effects::TRACE.with(|t| t.borrow().0.clone());
    let at = labels.iter().rposition(|l| l.starts_with(from));
    Ok(labels[at.ok_or_else(|| format!("no {from}"))?..].to_vec())
}

/// In a linked worktree too: its own tables hold only its `HEAD` and the like. Git may write
/// the tables anew, unflushed, with each command that writes a ref: `reset` and `checkout` do.
#[test]
fn refs_in_a_reftable_are_pinned_too() -> Result<(), String> {
    let Some(repo) = in_tables("park-pins-reftable")? else {
        return Ok(());
    };
    let linked = repo.path().join(".git/linked");
    let at = linked.to_str().ok_or("not Unicode")?;
    repo.git(&["worktree", "add", "-q", "-b", "linked", at, "main"])?;
    repo.git(&["branch", "elsewhere"])?;
    for (path, id, stacks) in [(repo.path(), "k6", 1), (&linked, "k9", 2)] {
        let git = |args: &[&str]| crate::git::run(Some(path), args);
        assert!(git(&["merge", "-q", "side"]).is_err());
        write(path, "b.txt", "b by hand\n")?;
        git(&["add", "b.txt"])?;
        write(path, "notes.txt", "notes, changed meanwhile\n")?;
        let tables = pins::tables(path)?;
        assert_eq!(tables.len(), stacks);
        assert!(tables.iter().all(|t| t.join("tables.list").is_file()));
        let common = repo.path().join(".git/reftable");
        assert_eq!(tables[0].canonicalize().ok(), common.canonicalize().ok());
        let mut parked = Parked::default();
        let flushed = |labels: &[String]| labels.iter().filter(|l| *l == "reftable-synced").count();
        let cleared = since("git:reset", || {
            parked = park(path, id, &["a.txt".to_owned()])?;
            Ok(())
        })?;
        assert_eq!(flushed(&cleared), stacks, "{cleared:?}");
        assert_eq!(repo.rev(&parked.ref_name())?, parked.snapshot);
        // Bringing it back checks its branch out.
        let branch = parked.branch.clone().ok_or("no branch")?;
        git(&["checkout", "-q", "--detach"])?;
        let checkout = format!("git:checkout -q --no-overwrite-ignore {branch}");
        let labels = since(&checkout, || bring_back(path, &parked))?;
        let written = labels.iter().position(|l| l.starts_with("git:read-tree"));
        assert_eq!(flushed(&labels[..written.ok_or("no read-tree")?]), stacks);
        assert_eq!(read(path, "b.txt").as_deref(), Some("b by hand\n"));
        assert!(git(&["rev-parse", "MERGE_HEAD"]).is_ok());
        let drop = || drop_to_branch(path, &parked).map(|_| ());
        let last = since("tables-synced:", drop)?;
        assert!(!last.iter().any(|l| l.starts_with("git:update-ref")));
    }
    Ok(())
}

/// Git keeps the commit picked, or what `--autostash` set aside, in the tables too, where the
/// archive, a copy of files, would miss it.
#[test]
fn what_only_the_tables_hold_is_not_put_aside() -> Result<(), String> {
    let Some(repo) = in_tables("park-reftable-pick")? else {
        return Ok(());
    };
    assert!(repo.git(&["cherry-pick", "side"]).is_err());
    let picked = repo.rev("CHERRY_PICK_HEAD")?;
    let refused = park(repo.path(), "r1", &["a.txt".to_owned()]);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("reftable")),
        "{refused:?}"
    );
    assert_eq!(repo.rev("CHERRY_PICK_HEAD")?, picked);
    repo.git(&["cherry-pick", "--abort"])?;
    write(repo.path(), "notes.txt", "mine from before\n")?;
    let merge = ["merge", "-q", "--autostash", "side"];
    assert!(repo.git(&merge).is_err());
    let refused = park(repo.path(), "r2", &["a.txt".to_owned()]);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("reftable")),
        "{refused:?}"
    );
    assert!(merging_now(&repo), "nothing changed");
    Ok(())
}
