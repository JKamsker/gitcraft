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

/// The boundaries of one ref pinned: the pack and its folders, the ref's file and its folders.
fn pinned(reference: &str) -> Vec<String> {
    vec![
        "entries-synced:objects/pack/pack".into(),
        "snapshot-packed".into(),
        format!("git:update-ref {reference}"),
        "file-synced".into(),
        format!("entries-synced:{reference}"),
        "snapshot-pinned".into(),
    ]
}

#[test]
fn objects_then_ref_are_durable_before_the_step_that_needs_them() {
    let parked = "refs/gitcraft/parked/test-id";
    let recovery = "refs/gitcraft/parked-recovery/test-id";
    let branch = "refs/heads/parked/merge-test-id";
    let config = "git:config branch.parked/merge-test-id.description";
    let moved = [
        "archive-moved".into(),
        format!("git:update-ref -d {parked}"),
        format!("entries-synced:{parked}"),
    ];
    let described = ["file-synced".into(), "entries-synced:config".into()];
    for (action, order) in [
        (
            "park",
            [
                pinned(parked),
                vec!["phase:Archived".into(), "git:reset".into()],
            ]
            .concat(),
        ),
        (
            "restore",
            [
                &["head-synced".into(), "git:read-tree".into()][..],
                &["head-synced".into(), "live-restore-synced".into()],
                &pinned(recovery),
                &moved,
            ]
            .concat(),
        ),
        (
            "drop",
            [
                &[config.into()][..],
                &described,
                &pinned(branch),
                &pinned(recovery),
                &moved,
            ]
            .concat(),
        ),
    ] {
        let (f, archive) = fixture(action);
        act(action, &f.0, archive.as_ref()).unwrap();
        let order: Vec<&str> = order.iter().map(String::as_str).collect();
        in_order(&labels(), &order);
        trace(None);
    }
}

/// Stopped between a ref's writing and its flush: what goes on from there flushes it too.
#[test]
fn a_ref_an_earlier_attempt_wrote_is_flushed_by_the_next() {
    for (action, reference, then) in [
        (
            "restore",
            "refs/gitcraft/parked-recovery/test-id",
            "archive-moved",
        ),
        (
            "drop",
            "refs/heads/parked/merge-test-id",
            "git:update-ref refs/gitcraft/parked-recovery/",
        ),
    ] {
        let written = format!("git:update-ref {reference}");
        let (f, parked) = fixture(action);
        act(action, &f.0, parked.as_ref()).unwrap();
        let stop = labels().iter().position(|l| l.starts_with(&written));
        let (f, parked) = fixture(action);
        kill(action, stop.unwrap() + 1, &f.0);
        trace(None);
        act(action, &f.0, parked.as_ref()).unwrap();
        let all = labels();
        assert!(!all.iter().any(|l| l.starts_with(&written)), "{all:#?}");
        let entries = format!("entries-synced:{reference}");
        in_order(&all, &["file-synced", &entries, then]);
        trace(None);
    }
}

/// The original ref can't be deleted (a stopped Git left `packed-refs.lock`): the archive has
/// moved, so the listing goes on with it, and deletes the ref once it can.
#[test]
fn a_ref_that_cannot_be_deleted_does_not_stop_the_listing() {
    let (stop, _) = boundary(&first("restore", "archive-moved"));
    let (f, parked) = fixture("restore");
    let p = parked.unwrap();
    kill("restore", stop, &f.0);
    crate::git::lock_refs(&f.0, true);
    for _ in 0..2 {
        assert_eq!(list_all(&f.0).unwrap(), (vec![p.clone()], Vec::new()));
        assert!(crate::git::refs(&f.0).contains_key(&p.ref_name()));
    }
    crate::git::lock_refs(&f.0, false);
    assert_eq!(list(&f.0).unwrap(), vec![p.clone()]);
    refs_clean(&f, &p);
    untouched(&f);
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

/// An object damaged past its first bytes looks whole until it is packed: the archive can't be
/// pinned again, yet it is listed.
#[test]
fn an_archive_that_cannot_be_packed_stays_listed() {
    for at in ["phase:Restored", "archive-moved"] {
        let (stop, _) = boundary(&first("restore", at));
        let (f, parked) = fixture("restore");
        let p = parked.unwrap();
        kill("restore", stop, &f.0);
        crate::git::forget_ref(&f.0, &format!("refs/gitcraft/parked-recovery/{}", p.id));
        crate::git::lose(&f.0, Some("end of blob"));
        pins::intact(&f.0, &p.snapshot).unwrap();
        for _ in 0..2 {
            assert_eq!(list_all(&f.0).unwrap(), (vec![p.clone()], Vec::new()));
        }
        crate::git::lose(&f.0, None);
        assert_eq!(list(&f.0).unwrap(), vec![p.clone()]);
        refs_clean(&f, &p);
        untouched(&f);
    }
}

/// An object already lost when the merge is put aside: refused, nothing changed or left.
#[test]
fn a_merge_git_lost_part_of_is_not_put_aside() {
    let (f, _) = fixture("park");
    crate::git::lose(&f.0, Some("blob"));
    let before = std::fs::read(f.0.join("file")).unwrap();
    let refused = park(&f.0, "test-id", &["file".into()]).unwrap_err();
    assert!(refused.contains("missing or damaged"), "{refused}");
    assert_eq!(std::fs::read(f.0.join("file")).unwrap(), before);
    assert!(f.0.join(".git/MERGE_HEAD").is_file());
    assert_eq!(list_all(&f.0).unwrap(), (Vec::new(), Vec::new()));
    untouched(&f);
}
