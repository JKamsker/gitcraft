//! A server for tests: it answers what it is told to, and counts what it is asked.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::analysis::findings::Report;
use crate::analysis::gate::{Analysis, Observation};
use crate::analysis::{Failure, Provider, Query};
use crate::tasks::Cancellation;

#[derive(Clone)]
pub(super) struct Fake {
    pub gate: Result<Observation, Failure>,
    /// Whether the findings read are of one analysis, or why they can't be read.
    pub new_code: Result<bool, Failure>,
    /// How often the findings were read.
    pub reads: Rc<Cell<usize>>,
    /// Cancelled while the findings are read.
    pub cancel: Option<Cancellation>,
    /// Whether the last read had been cancelled when it asked for the gate.
    pub stopped: Rc<Cell<bool>>,
}

impl Fake {
    pub(super) fn new(gate: Result<Observation, Failure>, reads: &Rc<Cell<usize>>) -> Self {
        Self {
            gate,
            new_code: Ok(true),
            reads: Rc::clone(reads),
            cancel: None,
            stopped: Rc::default(),
        }
    }
}

impl Provider for Fake {
    fn quality_gate(&mut self, _: &Query) -> Result<Observation, Failure> {
        self.stopped
            .set(crate::tasks::cancellation().is_cancelled());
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

thread_local! {
    static SERVER: RefCell<Option<Fake>> = const { RefCell::new(None) };
}

/// What `read::server` gives on this thread.
pub(super) fn get() -> Option<Fake> {
    SERVER.with(|s| s.borrow().clone())
}

/// Answers the reads of this thread with `fake` until the guard is dropped.
pub(super) fn set(fake: Fake) -> Guard {
    SERVER.with(|s| *s.borrow_mut() = Some(fake));
    Guard
}

pub(super) struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        SERVER.with(|s| *s.borrow_mut() = None);
    }
}
