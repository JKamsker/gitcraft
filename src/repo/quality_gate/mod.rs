//! The SonarQube quality gate of the checked-out branch or its pull request (issue #203,
//! slice 1): read in the background, re-evaluated against HEAD on every frame so that a moved
//! HEAD turns a result stale at once. Read-only; never sends repository contents. Slice 2 adds
//! the new-code metrics and findings of the same analysis, read in the same background job;
//! slice 3 places those findings in the diff's gutter (`overlay`) and opens a finding's file
//! at its line. The repository's own analyzers are here too (`external`, issue #173 item 17).

mod binding;
mod chip;
mod external;
mod new_code;
mod overlay;
mod schedule;
#[cfg(test)]
mod tab_tests;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use super::RepoTab;
use crate::analysis::findings::Report;
use crate::analysis::gate::{Observation, Verdict};
use crate::analysis::{Failure, Provider, Query};
use binding::Binding;
use schedule::Schedule;

/// A request whose answer never came (the tab was suspended) frees its slot after this; the
/// requests themselves time out much sooner.
const LOST_AFTER: Duration = Duration::from_secs(180);
/// How often a paused network (offline, metered) is looked at again.
const PAUSED_POLL: Duration = Duration::from_secs(30);

/// One answer, with what it was asked for.
#[derive(Clone, Debug)]
struct Answer {
    query: Query,
    connection: String,
    /// HEAD when it was asked; a moved HEAD asks again (the badge re-evaluates at once).
    head: String,
    result: Result<Observation, Failure>,
    /// New-code metrics and findings, read only for an analysis that was verified for `head`
    /// when it was read; `None` when they were not read.
    report: Option<Result<Report, Failure>>,
    at: Instant,
}

/// The gate, then (only when it is of `head`) the new-code results of the same analysis.
fn read(
    query: &Query,
    head: &str,
) -> (
    Result<Observation, Failure>,
    Option<Result<Report, Failure>>,
) {
    let observation = crate::analysis::sonar::live().and_then(|mut client| {
        let observation = client.quality_gate(query)?;
        Ok((observation, client))
    });
    let (observation, mut client) = match observation {
        Ok(found) => found,
        Err(failure) => return (Err(failure), None),
    };
    let head = Some(head).filter(|h| !h.is_empty());
    let verified = matches!(
        crate::analysis::gate::evaluate(&observation, head),
        Verdict::Passed | Verdict::Failed
    );
    let report = match &observation.analysis {
        // Results that could only be shown as stale are not read at all.
        Some(analysis) if verified => client.new_code(query, analysis).transpose(),
        _ => None,
    };
    (Ok(observation), report)
}

#[derive(Default)]
pub(super) struct State {
    answer: Option<Answer>,
    /// The request on its way: its number and when it started.
    loading: Option<(u64, Instant)>,
    requests: u64,
    /// When to read again, with backoff after failures and while pending.
    schedule: Schedule,
    /// The repository's own analyzers, which have nothing to do with the server.
    external: external::State,
}

impl State {
    /// Whether the repository's analyzers run, or are about to.
    pub(super) fn analyzing(&self) -> bool {
        self.external.busy()
    }
}

/// What the toolbar shows.
#[derive(Clone, Debug, PartialEq)]
enum Badge {
    /// A connection exists but this repository has no project binding.
    Unbound,
    /// Bound, without a configured connection.
    NoConnection,
    /// HEAD is detached or unborn: no branch to ask about.
    NoTarget,
    Checking,
    Failed(Failure),
    Verdict(Verdict),
}

impl State {
    fn arrived(&mut self, number: u64, answer: Answer) {
        if self.loading.is_none_or(|(n, _)| n != number) {
            return;
        }
        self.loading = None;
        match &answer.report {
            // A rate limit while reading findings holds off the next read like one of the gate.
            Some(Err(limited @ Failure::RateLimited(_))) => {
                self.schedule.answered(answer.at, &Err(limited.clone()));
            }
            _ => self.schedule.answered(answer.at, &answer.result),
        }
        self.answer = Some(answer);
    }

    /// The answer for exactly this query and connection; anything else is not shown.
    fn current(&self, query: &Query, connection: &str) -> Option<&Answer> {
        self.answer
            .as_ref()
            .filter(|a| &a.query == query && a.connection == connection)
    }
}

impl RepoTab {
    /// The binding, connection and query for this checkout; `Err` is the badge without one.
    fn gate_context(&self, ctx: &egui::Context) -> Result<(Binding, Query, String), Option<Badge>> {
        let account = crate::connections::current().choices.sonar;
        let Some(binding) = Binding::load(ctx, &self.path) else {
            return Err(account.configured().then_some(Badge::Unbound));
        };
        if !account.configured() {
            return Err(Some(Badge::NoConnection));
        }
        let query = binding
            .query(self.refs.current.as_deref(), &self.prs)
            .ok_or(Some(Badge::NoTarget))?;
        Ok((binding, query, account.identity()))
    }

    fn quality_gate_badge(&self, ctx: &egui::Context) -> Option<Badge> {
        let (binding, query, connection) = match self.gate_context(ctx) {
            Ok(found) => found,
            Err(badge) => return badge,
        };
        if binding.connection != connection {
            return Some(Badge::Failed(Failure::BindingMismatch));
        }
        let head = Some(self.refs.head.as_str()).filter(|h| !h.is_empty());
        Some(match self.quality_gate.current(&query, &connection) {
            None if self.quality_gate.loading.is_none()
                && !crate::network::background_may_run() =>
            {
                Badge::Failed(Failure::Offline)
            }
            None => Badge::Checking,
            Some(Answer { result: Err(f), .. }) => Badge::Failed(f.clone()),
            Some(Answer { result: Ok(o), .. }) => {
                Badge::Verdict(crate::analysis::gate::evaluate(o, head))
            }
        })
    }

    /// Starts a read when one is due and allowed; called while the toolbar is painted.
    fn poll_quality_gate(&mut self, ctx: &egui::Context, asked: bool) {
        if let Some((_, started)) = self.quality_gate.loading {
            if started.elapsed() < LOST_AFTER {
                return;
            }
            self.quality_gate.loading = None;
        }
        let Ok((binding, query, connection)) = self.gate_context(ctx) else {
            return;
        };
        if binding.connection != connection {
            return;
        }
        // Unknown for this query, or asked while HEAD was elsewhere (a commit, a pull).
        let stale = !self
            .quality_gate
            .current(&query, &connection)
            .is_some_and(|a| a.head == self.refs.head);
        let now = Instant::now();
        let due = self.quality_gate.schedule.due(now, asked, stale);
        let allowed = if asked {
            crate::network::refused().is_none()
        } else {
            crate::network::background_may_run()
        };
        if !allowed {
            // Offline or metered: looked at again later, without repainting every frame.
            ctx.request_repaint_after(PAUSED_POLL);
            return;
        }
        if !due {
            if let Some(next) = self.quality_gate.schedule.next {
                ctx.request_repaint_after(next.saturating_duration_since(now));
            }
            return;
        }
        self.read_quality_gate(ctx, query, connection);
    }

    fn read_quality_gate(&mut self, ctx: &egui::Context, query: Query, connection: String) {
        self.quality_gate.requests += 1;
        let number = self.quality_gate.requests;
        self.quality_gate.loading = Some((number, Instant::now()));
        let head = self.refs.head.clone();
        let (failed_query, failed_connection, failed_head) =
            (query.clone(), connection.clone(), head.clone());
        let failed = move |_: String| Answer {
            query: failed_query,
            connection: failed_connection,
            head: failed_head,
            result: Err(Failure::Busy),
            report: None,
            at: Instant::now(),
        };
        self.then_or(
            ctx,
            false,
            failed,
            move || {
                let (result, report) = read(&query, &head);
                Answer {
                    query,
                    connection,
                    head,
                    result,
                    report,
                    at: Instant::now(),
                }
            },
            move |tab, answer, _| {
                tab.quality_gate.arrived(number, answer);
                tab.gate_answer_changed();
            },
        );
    }
}
