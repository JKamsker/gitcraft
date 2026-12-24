//! One read against a fake provider: when findings are reused, what is kept on this computer
//! and what a cancelled or refused read leaves.
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use super::super::tab_tests::{HEAD, NEXT};
use super::*;
use crate::analysis::Target;
use crate::analysis::cache::test_folder;
use crate::analysis::gate::ServerGate;
use crate::tasks::{Cancellation, with_cancellation};

const NOW: i64 = 1_700_000_000;

/// Answers with an analysis of `revision`, counting the reads of its findings.
struct Fake {
    gate: Result<Observation, Failure>,
    new_code: Result<bool, Failure>,
    reads: Rc<Cell<usize>>,
    /// Cancelled while the findings are read.
    cancel: Option<Cancellation>,
}

impl Provider for Fake {
    fn quality_gate(&mut self, _: &Query) -> Result<Observation, Failure> {
        self.gate.clone()
    }

    fn new_code(&mut self, _: &Query, _: &Analysis) -> Result<Option<Report>, Failure> {
        self.reads.set(self.reads.get() + 1);
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
        self.new_code.clone().map(|consistent| {
            Some(Report {
                total: 7,
                consistent,
                ..Report::default()
            })
        })
    }
}

fn observation(key: &str) -> Observation {
    Observation {
        target: Target::Branch("main".into()),
        gate: ServerGate::Ok,
        analysis: Some(Analysis {
            key: Some(key.into()),
            date: None,
            revision: Some(HEAD.into()),
        }),
        pending: false,
        last_task_failed: false,
        failing: Vec::new(),
        dashboard: String::new(),
    }
}

fn wanted(head: &str) -> Wanted {
    Wanted {
        query: Query {
            project: "p".into(),
            target: Target::Branch("main".into()),
        },
        connection: "c".into(),
        head: head.into(),
    }
}

/// A server and what a tab and this computer know of it.
struct Setup {
    folder: PathBuf,
    reads: Rc<Cell<usize>>,
}

impl Setup {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "gitcraft-quality-gate-read-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        Self {
            folder,
            reads: Rc::default(),
        }
    }

    fn store(&self) -> Store {
        let _folder = test_folder::set(&self.folder);
        Store::user()
    }

    fn fake(&self, gate: Result<Observation, Failure>) -> Fake {
        Fake {
            gate,
            new_code: Ok(true),
            reads: Rc::clone(&self.reads),
            cancel: None,
        }
    }

    /// A read as after a restart: nothing known but what is on this computer.
    fn read(&self, fake: Fake, head: &str, asked: bool, now: i64) -> Answer {
        let request = Request {
            wanted: wanted(head),
            asked,
            known: None,
            store: self.store(),
        };
        read(Ok(fake), request, now)
    }

    fn saved(&self) -> Option<Saved> {
        let wanted = wanted(HEAD);
        self.store().load(&wanted.connection, &wanted.query)
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn read_at(answer: &Answer) -> Option<i64> {
    match &answer.report {
        Some(Ok(report)) => Some(report.read),
        _ => None,
    }
}

#[test]
fn findings_of_the_same_analysis_are_reused_for_a_while_unless_asked() {
    let setup = Setup::new("reuse");
    let now = crate::git::now();
    let one = || setup.fake(Ok(observation("AX-1")));
    let first = setup.read(one(), HEAD, false, now);
    assert_eq!((setup.reads.get(), read_at(&first)), (1, Some(now)));
    let again = setup.read(one(), HEAD, false, now + 300);
    assert_eq!(setup.reads.get(), 1, "the same analysis, minutes later");
    assert_eq!(read_at(&again), Some(now), "and it says when it was read");
    setup.read(one(), HEAD, true, now + 301);
    assert_eq!(setup.reads.get(), 2, "a refresh reads them again");
    setup.read(setup.fake(Ok(observation("AX-2"))), HEAD, false, now + 302);
    assert_eq!(setup.reads.get(), 3, "another analysis of the same commit");
    let limit = i64::try_from(REUSE_FOR.as_secs()).unwrap_or(0);
    let two = || setup.fake(Ok(observation("AX-2")));
    setup.read(two(), HEAD, false, now + 302 + limit);
    assert_eq!(setup.reads.get(), 4, "too old to reuse");
    setup.read(two(), HEAD, false, now);
    assert_eq!(setup.reads.get(), 5, "a clock set back proves no age");
}

#[test]
fn a_tabs_own_results_are_reused_without_any_file() {
    let reads = Rc::<Cell<usize>>::default();
    let report = Arc::new(Report {
        consistent: true,
        read: NOW,
        ..Report::default()
    });
    let known = |report: &Arc<Report>| {
        let Wanted {
            query, connection, ..
        } = wanted(HEAD);
        let saved = Saved::new(
            connection,
            query,
            observation("AX-1"),
            NOW,
            Some(Arc::clone(report)),
        );
        Some(Arc::new(saved))
    };
    let run = |known| {
        let fake = Fake {
            gate: Ok(observation("AX-1")),
            new_code: Ok(true),
            reads: Rc::clone(&reads),
            cancel: None,
        };
        let request = Request {
            wanted: wanted(HEAD),
            asked: false,
            known,
            store: Store::default(),
        };
        read(Ok(fake), request, NOW + 60)
    };
    let answer = run(known(&report));
    assert!(matches!(&answer.report, Some(Ok(r)) if Arc::ptr_eq(r, &report)));
    assert_eq!(reads.get(), 0);
    // Findings that were not of one analysis when they were read are read again.
    run(known(&Arc::new(Report {
        read: NOW,
        ..Report::default()
    })));
    assert_eq!(reads.get(), 1);
}

#[test]
fn an_analysis_of_another_commit_reads_no_findings_but_keeps_those_known() {
    let setup = Setup::new("moved");
    let now = crate::git::now();
    let one = || setup.fake(Ok(observation("AX-1")));
    setup.read(one(), HEAD, false, now);
    // A commit on top, then back: the findings read before are still those of the analysis.
    let moved = setup.read(one(), NEXT, false, now);
    assert!(moved.report.is_none());
    let back = setup.read(one(), HEAD, false, now);
    assert_eq!((setup.reads.get(), read_at(&back)), (1, Some(now)));
    // Another tab of the same branch, which has read no findings, does not lose them.
    let Wanted {
        query, connection, ..
    } = wanted(NEXT);
    let bare = Saved::new(connection, query, observation("AX-1"), now, None);
    let request = Request {
        wanted: wanted(NEXT),
        asked: false,
        known: Some(Arc::new(bare)),
        store: setup.store(),
    };
    read(Ok(one()), request, now);
    assert!(setup.saved().is_some_and(|s| s.report.is_some()));
    // An unsettled analysis replaces nothing that is kept.
    let pending = Observation {
        pending: true,
        ..observation("AX-2")
    };
    setup.read(setup.fake(Ok(pending)), HEAD, false, now);
    let kept = setup.saved().and_then(|s| s.observation.analysis);
    assert_eq!(kept.and_then(|a| a.key).as_deref(), Some("AX-1"));
    // Inconsistent findings are shown as such, and never kept.
    let mut spoiled = setup.fake(Ok(observation("AX-3")));
    spoiled.new_code = Ok(false);
    let answer = setup.read(spoiled, HEAD, false, now);
    assert!(matches!(&answer.report, Some(Ok(r)) if !r.consistent));
    assert!(setup.saved().is_some_and(|s| s.report.is_none()));
}

#[test]
fn transient_failures_keep_what_is_known_and_revoked_access_deletes_it() {
    let setup = Setup::new("failures");
    let now = crate::git::now();
    let transient = [
        Failure::Timeout,
        Failure::Unreachable,
        Failure::Http(503),
        Failure::RateLimited(Some(60)),
        Failure::Malformed,
    ];
    setup.read(setup.fake(Ok(observation("AX-1"))), HEAD, false, now);
    for failure in transient {
        let answer = setup.read(setup.fake(Err(failure.clone())), HEAD, false, now);
        assert_eq!(answer.result, Err(failure));
        assert!(answer.report.is_none(), "a failure shows no findings");
        assert!(setup.saved().is_some());
    }
    for failure in [
        Failure::MissingToken,
        Failure::Unauthorized,
        Failure::Forbidden,
        Failure::ProjectNotFound,
        Failure::WrongOrganization,
    ] {
        setup.read(setup.fake(Ok(observation("AX-1"))), HEAD, false, now);
        assert!(setup.saved().is_some());
        // Also when there is no client at all (the token was forgotten).
        let request = Request {
            wanted: wanted(HEAD),
            asked: false,
            known: None,
            store: setup.store(),
        };
        let answer = read(Err::<Fake, _>(failure.clone()), request, now);
        assert_eq!(answer.result, Err(failure));
        assert!(setup.saved().is_none());
    }
    // The gate may be read but not the issues: the findings known go.
    setup.read(setup.fake(Ok(observation("AX-1"))), HEAD, false, now);
    let mut refused = setup.fake(Ok(observation("AX-1")));
    refused.new_code = Err(Failure::Forbidden);
    setup.read(refused, HEAD, true, now);
    assert!(setup.saved().is_some_and(|s| s.report.is_none()));
    // The server has no analysis of the branch any more.
    let gone = Observation {
        analysis: None,
        ..observation("AX-1")
    };
    setup.read(setup.fake(Ok(gone)), HEAD, false, now);
    assert!(setup.saved().is_none());
}

#[test]
fn a_cancelled_read_keeps_nothing_and_tells_only_of_limits_and_refusals() {
    let setup = Setup::new("cancelled");
    let now = crate::git::now();
    let cancel = Cancellation::default();
    let mut fake = setup.fake(Ok(observation("AX-1")));
    fake.cancel = Some(cancel.clone());
    let answer = with_cancellation(cancel, || setup.read(fake, HEAD, false, now));
    assert_eq!(answer.result, Err(Failure::Cancelled));
    assert!(answer.report.is_none() && setup.saved().is_none());
    // The server's Retry-After must be honored even by the read that replaces this one.
    for told in [Failure::RateLimited(Some(90)), Failure::Forbidden] {
        let cancel = Cancellation::default();
        let mut fake = setup.fake(Ok(observation("AX-1")));
        fake.cancel = Some(cancel.clone());
        fake.new_code = Err(told.clone());
        let answer = with_cancellation(cancel, || setup.read(fake, HEAD, false, now));
        assert_eq!(answer.report, Some(Err(told)));
        assert!(setup.saved().is_none());
    }
    // What was saved before stays through a cancelled read, but not through a refusal.
    for (told, stays) in [(Failure::Timeout, true), (Failure::Forbidden, false)] {
        setup.read(setup.fake(Ok(observation("AX-1"))), HEAD, false, now);
        let cancel = Cancellation::default();
        let mut fake = setup.fake(Ok(observation("AX-2")));
        fake.cancel = Some(cancel.clone());
        fake.new_code = Err(told);
        with_cancellation(cancel, || setup.read(fake, HEAD, false, now));
        assert_eq!(setup.saved().is_some(), stays);
    }
}
