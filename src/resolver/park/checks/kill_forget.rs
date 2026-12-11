//! Real kills while a refused put-aside forgets what it kept (gap G5, `forgetting`). The
//! child parks with the user's file where the merge's branch has one: the put-aside is
//! refused after the manifest is written, and forgetting starts. Restart then finds the
//! archive whole and listed (killed before the rename), or nothing listed, and its first
//! listing finishes the forget: no folder, no tombstone, no ref.
use super::recording_checks::Fixture;
use super::recording_kill::{
    At, BUSY, IN_THE_WAY, UNTRACKED, boundary, first, fixture, last, live_original, restart, tree,
    untouched,
};
use super::recording_kill_child::{MARKER, kill};
use super::*;

const FORGOTTEN: &str = "not listed, finished by the next listing, live worktree untouched";

/// Each step of a forget, and the one before it.
const KEY: &[(At, &str)] = &[
    // The refusal is decided and nothing is forgotten yet: as a kill after the manifest.
    (
        At {
            before: Some("forget-tombstoned"),
            ..last("park-refused", "git:")
        },
        BUSY,
    ),
    (first("park-refused", "forget-tombstoned"), FORGOTTEN),
    (first("park-refused", "forget-tombstone-durable"), FORGOTTEN),
    (
        first("park-refused", "git:update-ref -d refs/gitcraft/parked/"),
        FORGOTTEN,
    ),
    // The tombstone holds a manifest and no journal: what G5 listed as a parked merge.
    (first("park-refused", "forget-journal-removed"), FORGOTTEN),
    (first("park-refused", "forget-removed"), FORGOTTEN),
];

fn pinned(f: &Fixture) -> bool {
    run(
        &f.0,
        &[
            "rev-parse",
            "-q",
            "--verify",
            "refs/gitcraft/parked/test-id",
        ],
    )
    .is_ok()
}

fn intact(f: &Fixture) {
    untouched(f);
    live_original(f);
    assert_eq!(std::fs::read(f.0.join(IN_THE_WAY)).unwrap(), UNTRACKED);
}

/// After a kill past the rename: whatever is left is never an archive, and the first
/// listing finishes the forget. Replaying it changes nothing.
fn forgotten(f: &Fixture, at: &str) -> &'static str {
    intact(f);
    let root = crate::agent::repo_file(&f.0, "parked").unwrap();
    let left: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(
        left.iter().all(|n| forgetting::is_tombstone(n)),
        "{at}: {left:?}"
    );
    assert!(discovery::identities(&f.0).unwrap().is_empty(), "{at}");
    let tomb = root.join(".forgetting-test-id");
    if at.contains("forget-journal-removed") {
        // The G5 state, only under the tombstone's name.
        assert!(tomb.join("parked.json").is_file(), "{at}");
        assert!(!tomb.join("journal-v1").exists(), "{at}");
    }
    assert_eq!(list_all(&f.0).unwrap(), (Vec::new(), Vec::new()), "{at}");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0, "{at}");
    assert!(!pinned(f), "{at}: the ref outlived the forget");
    let settled = tree(&f.0);
    assert_eq!(list_all(&f.0).unwrap(), (Vec::new(), Vec::new()), "{at}");
    forget(&f.0, "test-id").unwrap();
    assert_eq!(tree(&f.0), settled, "{at}: replay changed files");
    intact(f);
    FORGOTTEN
}

/// Recording only, no child: every forget boundary exists at a stable number.
#[test]
fn forget_boundaries_exist_and_are_numbered_deterministically() {
    for (at, _) in KEY {
        assert_eq!(boundary(at), boundary(at), "{}", at.prefix);
    }
}

#[test]
fn a_real_kill_while_forgetting_restarts_whole_or_forgotten() {
    for (at, expected) in KEY {
        let (stop, label) = boundary(at);
        let (f, _) = fixture(at.action);
        let log = kill(at.action, stop, &f.0);
        assert!(log.contains(&format!("{MARKER}{stop}: {label}")), "{log}");
        let name = format!("{} {stop} ({label})", at.action);
        let outcome = if *expected == FORGOTTEN {
            forgotten(&f, &name)
        } else {
            assert!(pinned(&f), "{name}");
            restart(&f, at.action, None, &name)
        };
        assert_eq!(outcome, *expected, "{name}");
        eprintln!("killed {name}: {outcome}");
    }
    eprintln!(
        "real kills while forgetting: {} boundaries restarted",
        KEY.len()
    );
}
