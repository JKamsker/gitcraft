//! Real kills while the agent run record's folder is made reachable (gap G6,
//! `create_reachable`). The record keeps its receipts in `gitcraft/resolver/<id>`, created with
//! any missing parent; that folder and each one above it are now flushed. A kill at each new
//! boundary leaves the folder (a process kill keeps what was created), touches nothing of the
//! worktree or of the parked merges, and making it reachable again completes, changing no byte.
use super::recording_checks::{Fixture, labels, trace};
use super::recording_kill::{At, RECORD, boundary, first, fixture, last, live_original, tree};
use super::recording_kill_child::{MARKER, kill};
use super::*;

const KEPT: &str = "folder kept, made reachable again, worktree and parked merges untouched";

/// Where the production record of the run `test-id` is kept (`record::kept_dir`).
pub(super) fn record_dir(repo: &Path) -> PathBuf {
    crate::agent::repo_file(repo, "resolver/test-id").unwrap()
}

/// The folder created; its own flush; the last ancestor's flush.
const KEY: &[(At, &str)] = &[
    (first(RECORD, "record-dir-created"), KEPT),
    (first(RECORD, "directory-synced"), KEPT),
    (last(RECORD, "directory-synced"), KEPT),
];

/// After the kill: the folder is there, nothing else changed, and the retry flushes it and
/// every folder gitcraft made above it (`resolver/`, `gitcraft/`, the Git directory) again.
fn kept(f: &Fixture, at: &str) -> &'static str {
    f.proof();
    live_original(f);
    let dir = record_dir(&f.0);
    assert!(dir.is_dir(), "{at}");
    assert_eq!(list_all(&f.0).unwrap(), (Vec::new(), Vec::new()), "{at}");
    let settled = tree(&f.0);
    trace(None);
    create_reachable(&dir).unwrap();
    let synced = labels().iter().filter(|l| *l == "directory-synced").count();
    assert!(synced >= 4, "{at}: {:?}", labels());
    assert_eq!(tree(&f.0), settled, "{at}: the retry changed files");
    live_original(f);
    KEPT
}

/// Recording only, no child: every record boundary exists at a stable number.
#[test]
fn record_boundaries_exist_and_are_numbered_deterministically() {
    for (at, _) in KEY {
        assert_eq!(boundary(at), boundary(at), "{}", at.prefix);
    }
}

#[test]
fn a_real_kill_while_keeping_a_run_record_leaves_it_reachable_on_retry() {
    for (at, expected) in KEY {
        let (stop, label) = boundary(at);
        let (f, _) = fixture(at.action);
        let log = kill(at.action, stop, &f.0);
        assert!(log.contains(&format!("{MARKER}{stop}: {label}")), "{log}");
        let name = format!("{} {stop} ({label})", at.action);
        assert_eq!(kept(&f, &name), *expected, "{name}");
        eprintln!("killed {name}: {expected}");
    }
    eprintln!("real kills keeping a run record: {} boundaries", KEY.len());
}
