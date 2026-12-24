//! One read of the quality gate, in the background: the gate, then (only when it is of the
//! open commit) the new-code results of the same analysis, and what is kept of both on this
//! computer.
//!
//! A repeated read of an analysis whose findings were read less than [`REUSE_FOR`] ago reuses
//! them: the gate, which says which analysis is the newest, is always read afresh, and one
//! analysis's findings only change when somebody changes an issue's status in SonarQube. That
//! saves up to fifteen requests of every periodic read. A refresh the user asks for never
//! reuses anything.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::analysis::cache::{Saved, Store};
use crate::analysis::findings::Report;
use crate::analysis::gate::{Analysis, Observation, Verdict, evaluate};
use crate::analysis::{Failure, Provider, Query};

/// How long the findings of one analysis are reused by background reads.
pub(super) const REUSE_FOR: Duration = Duration::from_secs(30 * 60);

/// What a read is for. A read for anything else than what the checkout wants now is stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Wanted {
    pub query: Query,
    pub connection: String,
    pub head: String,
}

/// One answer, with what it was asked for.
#[derive(Clone, Debug)]
pub(super) struct Answer {
    pub query: Query,
    pub connection: String,
    /// HEAD when it was asked; a moved HEAD asks again (the badge re-evaluates at once).
    pub head: String,
    pub result: Result<Observation, Failure>,
    /// New-code metrics and findings, read only for an analysis that was verified for `head`
    /// when it was read; `None` when they were not read.
    pub report: Option<Result<Arc<Report>, Failure>>,
    pub at: Instant,
}

impl Answer {
    /// A read that gave nothing but `failure`.
    pub(super) fn failed(wanted: Wanted, failure: Failure) -> Self {
        Self {
            query: wanted.query,
            connection: wanted.connection,
            head: wanted.head,
            result: Err(failure),
            report: None,
            at: Instant::now(),
        }
    }

    /// Whether access was refused, to the gate or to the findings.
    pub(super) fn refused(&self) -> bool {
        self.result.as_ref().is_err_and(revoked)
            || matches!(&self.report, Some(Err(failure)) if revoked(failure))
    }

    pub(super) fn of(&self, query: &Query, connection: &str) -> bool {
        &self.query == query && self.connection == connection
    }
}

/// The server of the profile the calling worker runs for; tests put their own in its place.
pub(super) fn server() -> Result<Box<dyn Provider>, Failure> {
    #[cfg(test)]
    if let Some(fake) = super::fake_server::get() {
        return Ok(Box::new(fake));
    }
    Ok(Box::new(crate::analysis::sonar::live()?))
}

/// What a read needs besides the server.
pub(super) struct Request {
    pub wanted: Wanted,
    /// The user asked for it: nothing is reused.
    pub asked: bool,
    /// The last results this tab has of the query, if any.
    pub known: Option<Arc<Saved>>,
    pub store: Store,
}

/// Reads what `request` wants from `client`; `now` is Unix seconds. A read whose task was
/// cancelled answers [`Failure::Cancelled`] and keeps nothing, except that a rate limit and
/// refused access are always reported: they are about more than this read.
pub(super) fn read(
    client: Result<Box<dyn Provider>, Failure>,
    request: Request,
    now: i64,
) -> Answer {
    let Request {
        wanted,
        asked,
        known,
        store,
    } = request;
    let observed = client.and_then(|mut client| {
        let observation = client.quality_gate(&wanted.query)?;
        Ok((observation, client))
    });
    let (mut result, mut report) = match observed {
        Err(failure) => (Err(failure), None),
        Ok((observation, mut client)) => {
            // This computer may have the findings of an analysis the tab has none of (another
            // tab read them).
            let known = observation.analysis.as_ref().and_then(|analysis| {
                known
                    .filter(|known| known.report_of(analysis).is_some())
                    .or_else(|| store.load(&wanted.connection, &wanted.query).map(Arc::new))
            });
            let report = match &observation.analysis {
                // Results that could only be shown as stale are not read at all.
                Some(analysis) if of_head(&observation, &wanted.head) => {
                    match known
                        .as_deref()
                        .filter(|_| !asked)
                        .and_then(|known| reusable(known, analysis, now))
                    {
                        Some(report) => Some(Ok(report)),
                        None => client
                            .new_code(&wanted.query, analysis)
                            .transpose()
                            .map(|read| {
                                read.map(|report| {
                                    Arc::new(Report {
                                        read: now,
                                        ..report
                                    })
                                })
                            }),
                    }
                }
                _ => None,
            };
            if matches!(&report, Some(Err(failure)) if revoked(failure)) {
                // Before anything is kept, and also when the read was cancelled.
                store.forget_project(&wanted.connection, &wanted.query.project);
            }
            if !crate::tasks::cancellation().is_cancelled() {
                keep(&store, &wanted, &observation, report.as_ref(), known, now);
            }
            (Ok(observation), report)
        }
    };
    if let Err(failure) = &result
        && revoked(failure)
    {
        // Access is to the whole project, not to one branch.
        store.forget_project(&wanted.connection, &wanted.query.project);
    }
    let told = |f: &Failure| matches!(f, Failure::RateLimited(_)) || revoked(f);
    if crate::tasks::cancellation().is_cancelled()
        && !result.as_ref().is_err_and(told)
        && !matches!(&report, Some(Err(failure)) if told(failure))
    {
        (result, report) = (Err(Failure::Cancelled), None);
    }
    Answer {
        query: wanted.query,
        connection: wanted.connection,
        head: wanted.head,
        result,
        report,
        at: Instant::now(),
    }
}

/// Whether the observation is proven to be of `head`.
fn of_head(observation: &Observation, head: &str) -> bool {
    let head = Some(head).filter(|h| !h.is_empty());
    matches!(
        evaluate(observation, head),
        Verdict::Passed | Verdict::Failed
    )
}

/// The known findings of exactly `analysis`, while they are recent enough. A clock set back
/// (findings read in the future) reuses nothing.
fn reusable(known: &Saved, analysis: &Analysis, now: i64) -> Option<Arc<Report>> {
    let report = known.report_of(analysis)?;
    let age = u64::try_from(now.checked_sub(report.read)?).ok()?;
    (age < REUSE_FOR.as_secs()).then(|| Arc::clone(report))
}

/// Keeps a settled observation, with the findings of its analysis: those just read, else those
/// known (an analysis no longer of HEAD may be again, after a checkout).
fn keep(
    store: &Store,
    wanted: &Wanted,
    observation: &Observation,
    report: Option<&Result<Arc<Report>, Failure>>,
    known: Option<Arc<Saved>>,
    now: i64,
) {
    if observation.pending || !store.keeps() {
        return;
    }
    let Some(analysis) = &observation.analysis else {
        // The server has no analysis (any more).
        store.forget(&wanted.connection, &wanted.query);
        return;
    };
    if matches!(report, Some(Err(failure)) if unreadable(failure)) {
        // Not even the gate may be read any more: `read` has deleted all there was.
        return;
    }
    let report = match report {
        Some(Ok(report)) => Some(Arc::clone(report)).filter(|r| r.consistent),
        Some(Err(failure)) if revoked(failure) => None,
        _ => known.and_then(|known| known.report_of(analysis).cloned()),
    };
    store.save(&Saved::new(
        wanted.connection.clone(),
        wanted.query.clone(),
        observation.clone(),
        now,
        report,
    ));
}

/// Whether a failure says that these results may not be read with this connection (any
/// more): what was kept of them goes too.
pub(super) fn revoked(failure: &Failure) -> bool {
    matches!(
        failure,
        Failure::MissingToken
            | Failure::Unauthorized
            | Failure::Forbidden
            | Failure::ProjectNotFound
            | Failure::WrongOrganization
    )
}

/// Whether a failure to read the findings says that the gate may not be read either (any more):
/// only Browse permission can be missing for the one and not the other.
pub(super) fn unreadable(failure: &Failure) -> bool {
    revoked(failure) && *failure != Failure::Forbidden
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
