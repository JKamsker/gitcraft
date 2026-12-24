//! Forgetting a put-aside, stopped at each step (gap G5 of the durability audit): what is left
//! is never listed, and the next listing finishes it. Real Git; stops are injected errors at
//! the effect boundaries (the recovery harness kills a real process at the same ones).
use super::*;

/// A merge of `side` that deletes `gone.txt`, which the user wrote again since, untracked:
/// putting it aside is refused once all of it is kept (the reset would write over it).
fn refused_after_keeping(name: &str) -> Result<Repo, String> {
    let repo = Repo::new(name)?;
    conflict(
        &repo,
        &[("gone.txt", Some("gone\n"))],
        &[("gone.txt", None)],
    )?;
    write(repo.path(), "gone.txt", "USER DATA\n")?;
    Ok(repo)
}

/// The names in `parked/`: archives and tombstones alike.
fn entries(repo: &Repo) -> Result<Vec<String>, String> {
    let root = crate::agent::repo_file(repo.path(), "parked")?;
    let Ok(dir) = std::fs::read_dir(root) else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    for entry in dir {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        names.push(name.to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// Where `label` is among `steps`.
fn at(steps: &[String], label: &str) -> Result<usize, String> {
    steps
        .iter()
        .position(|l| l == label)
        .ok_or_else(|| format!("no boundary {label} in {steps:?}"))
}

fn pinned(repo: &Repo, id: &str) -> bool {
    let name = format!("{REF_PREFIX}{id}");
    repo.git(&["rev-parse", "-q", "--verify", &name]).is_ok()
}

/// Boundaries are counted from here; the `stop`th fails.
fn traced(stop: Option<usize>) {
    effects::TRACE.with(|t| *t.borrow_mut() = (Vec::new(), stop));
}

fn labels() -> Vec<String> {
    effects::TRACE.with(|t| t.borrow().0.clone())
}

fn put_aside(repo: &Repo, id: &str) -> Result<Parked, String> {
    park(repo.path(), id, &["a.txt".to_owned()])
}

#[test]
fn a_put_aside_refused_after_it_was_kept_leaves_nothing_behind() -> Result<(), String> {
    let repo = refused_after_keeping("park-forget-refused")?;
    let before = state(&repo)?;
    traced(None);
    let refused = put_aside(&repo, "r1");
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("gone.txt")),
        "{refused:?}"
    );
    // It was kept whole (manifest and ref) before it was forgotten, in order.
    let steps = labels();
    let unpinned = "git:update-ref -d refs/gitcraft/parked/r1";
    assert!(at(&steps, "archive-manifest-written")? < at(&steps, "forget-tombstoned")?);
    assert!(at(&steps, "forget-tombstone-durable")? < at(&steps, unpinned)?);
    assert!(at(&steps, unpinned)? < at(&steps, "forget-removed")?);
    assert_eq!(state(&repo)?, before, "nothing of the merge changed");
    assert_eq!(
        read(repo.path(), "gone.txt").as_deref(),
        Some("USER DATA\n")
    );
    assert!(entries(&repo)?.is_empty(), "no folder, no tombstone");
    assert!(!pinned(&repo, "r1"));
    assert_eq!(list_all(repo.path())?, (Vec::new(), Vec::new()));
    Ok(())
}

#[test]
fn a_forget_stopped_at_any_step_is_never_listed_and_the_next_listing_finishes_it()
-> Result<(), String> {
    let steps = {
        let repo = refused_after_keeping("park-forget-steps")?;
        traced(None);
        let _ = put_aside(&repo, "s1");
        labels()
    };
    let first = at(&steps, "forget-tombstoned")?;
    let unpinned = at(&steps, "git:update-ref -d refs/gitcraft/parked/s1")?;
    assert!(first < unpinned, "{steps:?}");
    assert_eq!(steps.last().map(String::as_str), Some("forget-removed"));
    for stop in first + 1..=steps.len() {
        let repo = refused_after_keeping(&format!("park-forget-step-{stop}"))?;
        let before = state(&repo)?;
        traced(Some(stop));
        assert!(put_aside(&repo, "s1").is_err());
        traced(None);
        let step = &steps[stop - 1];
        // Stopped after the rename: what is left is a tombstone, whatever it still holds.
        assert!(entries(&repo)?.len() <= 1, "{step}");
        assert!(
            entries(&repo)?.iter().all(|n| n == ".forgetting-s1"),
            "{step}"
        );
        assert!(discovery::identities(repo.path())?.is_empty(), "{step}");
        assert_eq!(pinned(&repo, "s1"), stop <= unpinned, "{step}");
        assert_eq!(list_all(repo.path())?, (Vec::new(), Vec::new()), "{step}");
        assert!(
            entries(&repo)?.is_empty(),
            "{step}: the listing finished it"
        );
        assert!(!pinned(&repo, "s1"), "{step}");
        assert_eq!(state(&repo)?, before, "{step}");
        assert_eq!(
            read(repo.path(), "gone.txt").as_deref(),
            Some("USER DATA\n")
        );
    }
    Ok(())
}

/// The state a recursive delete stopped halfway left before tombstones: a manifest whose
/// journal is gone. Under the tombstone's name it is no parked merge.
#[test]
fn a_tombstone_with_a_manifest_and_no_journal_is_never_listed() -> Result<(), String> {
    let repo = mid_merge("park-forget-g5")?;
    let parked = put_aside(&repo, "g5")?;
    let dir = folder(repo.path(), "g5")?;
    let tomb = dir.with_file_name(".forgetting-g5");
    std::fs::rename(&dir, &tomb).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(tomb.join("journal-v1")).map_err(|e| e.to_string())?;
    assert!(tomb.join("parked.json").is_file());
    assert!(discovery::archives(repo.path())?.is_empty());
    assert!(discovery::identities(repo.path())?.is_empty());
    assert!(
        pinned(&repo, &parked.id),
        "the ref outlives the folder's name"
    );
    assert_eq!(list_all(repo.path())?, (Vec::new(), Vec::new()));
    assert!(entries(&repo)?.is_empty());
    assert!(!pinned(&repo, &parked.id), "and goes with the tombstone");
    Ok(())
}

/// A tombstone left of an id put aside again since: the new one, and its ref, stay.
#[test]
fn a_stale_tombstone_never_takes_the_ref_of_its_ids_new_put_aside() -> Result<(), String> {
    let repo = mid_merge("park-forget-stale")?;
    let before = state(&repo)?;
    let parked = put_aside(&repo, "n1")?;
    let tomb = folder(repo.path(), "n1")?.with_file_name(".forgetting-n1");
    std::fs::create_dir_all(tomb.join("raw")).map_err(|e| e.to_string())?;
    std::fs::write(tomb.join("parked.json"), b"{}").map_err(|e| e.to_string())?;
    assert_eq!(list_all(repo.path())?, (vec![parked.clone()], Vec::new()));
    assert_eq!(entries(&repo)?, vec!["n1".to_owned()], "the tombstone went");
    assert!(pinned(&repo, "n1"));
    bring_back(repo.path(), &parked)?;
    assert_eq!(state(&repo)?, before);
    // A tombstone of the same id is no obstacle to forgetting it either.
    let again = refused_after_keeping("park-forget-stale-again")?;
    let tomb = folder(again.path(), "n1")?.with_file_name(".forgetting-n1");
    std::fs::create_dir_all(&tomb).map_err(|e| e.to_string())?;
    std::fs::write(tomb.join("x"), b"x").map_err(|e| e.to_string())?;
    assert!(put_aside(&again, "n1").is_err());
    assert!(entries(&again)?.is_empty());
    assert!(!pinned(&again, "n1"));
    Ok(())
}

#[test]
fn an_id_named_like_a_tombstone_is_refused() -> Result<(), String> {
    let repo = mid_merge("park-forget-name")?;
    let before = state(&repo)?;
    let refused = put_aside(&repo, ".forgetting-x");
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.contains("Invalid recovery id")),
        "{refused:?}"
    );
    assert_eq!(state(&repo)?, before);
    assert!(entries(&repo)?.is_empty());
    Ok(())
}
