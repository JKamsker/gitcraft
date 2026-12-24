//! Gap G7: the snapshot's objects and refs are durable before what relies on them, and a
//! snapshot Git lost is refused before anything is written. The recording fake refuses every
//! ref or pack written without the settings that flush it.
use super::recording_checks::{labels, trace};
use super::recording_kill::{act, boundary, first, fixture, tree, untouched};
use super::recording_kill_child::kill;
use super::recording_regressions::refs_clean;
use super::*;

/// Where the first boundary starting with each of `order` is: they come in that order.
fn in_order(all: &[String], order: &[&str]) {
    let mut from = 0;
    for step in order {
        let at = all[from..].iter().position(|l| l.starts_with(step));
        from += at.unwrap_or_else(|| panic!("{step} not after {from} in {all:#?}")) + 1;
    }
}

#[test]
fn objects_then_ref_are_durable_before_the_step_that_needs_them() {
    let pinned = |reference: &'static str| ["snapshot-packed", reference, "snapshot-pinned"];
    for (action, reference, then) in [
        ("park", "git:update-ref refs/gitcraft/parked/", "phase:Arch"),
        (
            "restore",
            "git:update-ref refs/gitcraft/parked-recovery/",
            "archive-moved",
        ),
        ("drop", "git:update-ref refs/heads/parked/", "archive-moved"),
    ] {
        let (f, parked) = fixture(action);
        act(action, &f.0, parked.as_ref()).unwrap();
        in_order(&labels(), &[&pinned(reference)[..], &[then]].concat());
        trace(None);
    }
    // The worktree is cleared only after all of it.
    let (f, _) = fixture("park");
    act("park", &f.0, None).unwrap();
    in_order(
        &labels(),
        &["snapshot-pinned", "phase:Archived", "git:reset"],
    );
}

/// The commit, one of its parents or a file's object: bring back and drop write nothing at all
/// and name the archive, which stays listed; given back, both go through.
#[test]
fn a_lost_snapshot_is_refused_before_any_write_and_the_archive_named() {
    for lost in ["snapshot", "theirs", "blob"] {
        let (f, parked) = fixture("restore");
        let p = parked.unwrap();
        let dir = folder(&f.0, &p.id).unwrap();
        crate::git::lose(&f.0, Some(lost));
        let before = tree(&f.0);
        for refused in [
            bring_back(&f.0, &p),
            drop_to_branch(&f.0, &p).map(|_| ()),
            bring_back(&f.0, &p),
        ] {
            let e = refused.unwrap_err();
            assert!(e.contains("no longer has all of the snapshot"), "{e}");
            assert!(e.contains(&dir.display().to_string()), "{e}");
        }
        assert_eq!(list(&f.0).unwrap(), vec![p.clone()], "{lost}");
        assert_eq!(tree(&f.0), before, "{lost}: a refusal wrote files");
        assert_eq!(journal::latest(&dir).unwrap(), Some(journal::Phase::Parked));
        untouched(&f);
        crate::git::lose(&f.0, None);
        bring_back(&f.0, &p).unwrap();
        drop_to_branch(&f.0, &p).unwrap();
        refs_clean(&f, &p);
        untouched(&f);
    }
}

/// Killed once restored, or once the archive moved; then its recovery ref and an object are
/// gone too. It can't be pinned again, but it is still listed, and hides no other archive.
#[test]
fn an_archive_whose_snapshot_is_lost_after_a_kill_stays_listed() {
    for (action, at, lost) in [
        ("restore", "phase:Restored", "blob"),
        ("restore", "archive-moved", "snapshot"),
        ("restore", "archive-moved", "head"),
        ("drop", "archive-moved", "blob"),
    ] {
        let (stop, _) = boundary(&first(action, at));
        let (f, parked) = fixture(action);
        let p = parked.unwrap();
        kill(action, stop, &f.0);
        let recovery = format!("refs/gitcraft/parked-recovery/{}", p.id);
        crate::git::forget_ref(&f.0, &recovery);
        crate::git::lose(&f.0, Some(lost));
        for _ in 0..2 {
            assert_eq!(list_all(&f.0).unwrap(), (vec![p.clone()], Vec::new()));
        }
        let e = drop_to_branch(&f.0, &p).unwrap_err();
        let archive = discovery::recovery_location(&f.0, &p).unwrap();
        assert!(e.contains(&archive.display().to_string()), "{e}");
        untouched(&f);
        // Given back, the next listing finishes what the kill stopped.
        crate::git::lose(&f.0, None);
        assert_eq!(list(&f.0).unwrap(), vec![p.clone()]);
        refs_clean(&f, &p);
        untouched(&f);
    }
}

/// A parked ref a power cut took (written unflushed by an older version) is pinned again by
/// listing, before Git's garbage collection can remove the snapshot.
#[test]
fn listing_pins_a_parked_snapshot_again() {
    let (f, parked) = fixture("restore");
    let p = parked.unwrap();
    crate::git::forget_ref(&f.0, &p.ref_name());
    assert_eq!(list(&f.0).unwrap(), vec![p.clone()]);
    assert_eq!(crate::git::refs(&f.0).get(&p.ref_name()), Some(&p.snapshot));
    let settled = tree(&f.0);
    assert_eq!(list(&f.0).unwrap(), vec![p]);
    assert_eq!(tree(&f.0), settled);
}
