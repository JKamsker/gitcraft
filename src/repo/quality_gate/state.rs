//! What a tab knows of the quality gate: the latest answer, the last good ones of a few
//! branches and pull requests, the read on its way (and why it was stopped), and when to read
//! again. No I/O here.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::read::{Answer, Wanted, revoked, unreadable};
use super::schedule::{REFRESH, Schedule};
use crate::analysis::cache::Saved;
use crate::analysis::{Failure, Query};
use crate::tasks::Cancellation;

/// A read whose answer never came frees its slot after this: longer than the at most 23
/// requests of one read can take, each with its 15-second timeout.
pub(super) const LOST_AFTER: Duration = Duration::from_secs(400);
/// The branches and pull requests whose last good results a tab keeps.
pub(super) const KEPT: usize = 8;

/// The last good results of one query.
struct Kept {
    saved: Arc<Saved>,
    /// The answer they came with, while nothing has cast doubt on it. `None` for results
    /// restored from this computer and after a failed read: those are only ever the *last
    /// known* results, never the badge.
    answer: Option<Answer>,
}

/// A read on its way.
pub(super) struct Loading {
    pub number: u64,
    pub started: Instant,
    pub wanted: Wanted,
    pub cancel: Cancellation,
    /// The lifetime of the tab it answers to: once that ended (the tab was suspended), the
    /// answer never comes.
    pub tab: Cancellation,
}

#[derive(Default)]
pub(in crate::repo) struct State {
    pub(super) answer: Option<Answer>,
    /// By last use, the newest last; at most [`KEPT`].
    kept: Vec<Kept>,
    pub(super) loading: Option<Loading>,
    pub(super) requests: u64,
    /// When to read again, with backoff after failures and while pending.
    pub(super) schedule: Schedule,
    /// A refresh asked for while a stopped read was still winding down.
    pub(super) asked: bool,
    /// What the user cancelled the read of, and until when it is left alone.
    held: Option<(Wanted, Instant)>,
    /// Whether expired results on this computer were cleared since the tab opened.
    pub(super) tidied: bool,
    /// The query and connection last followed.
    followed: Option<(Query, String)>,
    /// `Store::tokens` when these results were read.
    pub(super) tokens: u64,
    /// The repository's own analyzers, which have nothing to do with the server.
    pub(super) external: super::external::State,
}

impl State {
    /// Whether the repository's analyzers run, or are about to.
    pub(in crate::repo) fn analyzing(&self) -> bool {
        self.external.busy()
    }

    /// Whether the read on its way was stopped and only winds down (the request it waits for
    /// can't be interrupted, only the ones after it).
    fn stopping(&self) -> bool {
        self.loading
            .as_ref()
            .is_some_and(|l| l.cancel.is_cancelled())
    }

    /// Whether the user waits for a read (which can be cancelled).
    pub(super) fn reading(&self) -> bool {
        self.asked || (self.loading.is_some() && !self.stopping())
    }

    /// Notes whether a refresh is asked for: that also ends the hold of a cancelled read.
    pub(super) fn ask(&mut self, asked: bool) {
        self.asked = asked;
        if asked {
            self.held = None;
        }
    }

    /// Follows the checkout to `target`; whether that is another query or connection than
    /// before, whose results must not stay on show.
    pub(super) fn follow(&mut self, target: Option<(&Query, &str)>) -> bool {
        let same = match (&self.followed, target) {
            (Some((query, connection)), Some((q, c))) => query == q && connection == c,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.followed = target.map(|(q, c)| (q.clone(), c.to_owned()));
            if self.schedule.failure == Some(Failure::PullRequestsUnsupported) {
                // That is about pull requests only: a plain branch need not wait for it.
                self.schedule = Schedule::default();
            }
        }
        !same
    }

    /// Whether a new read may start now that `wanted` is wanted: not while another one is on
    /// its way. One for something else is stopped, and the new one starts when its current
    /// request ends, so that a tab never has two reads running.
    pub(super) fn slot(&mut self, wanted: Option<&Wanted>) -> bool {
        let Some(loading) = &self.loading else {
            return true;
        };
        if loading.tab.is_cancelled() {
            self.loading = None;
            return true;
        }
        if wanted != Some(&loading.wanted) {
            loading.cancel.cancel();
        }
        false
    }

    /// Gives up on a read whose answer never came: a timeout, so that it is backed off from
    /// like one. Whether what is shown may have changed.
    pub(super) fn give_up_lost(&mut self) -> bool {
        let Some(loading) = self
            .loading
            .as_ref()
            .filter(|l| l.started.elapsed() >= LOST_AFTER && !l.tab.is_cancelled())
        else {
            return false;
        };
        let (number, cancel) = (loading.number, loading.cancel.clone());
        let lost = Answer::failed(loading.wanted.clone(), Failure::Timeout);
        let changed = self.arrived(number, lost);
        cancel.cancel();
        changed
    }

    /// Notes a read of `wanted` that starts now; its number, for [`Self::arrived`].
    pub(super) fn start(&mut self, wanted: Wanted, cancel: Cancellation, tab: Cancellation) -> u64 {
        self.requests += 1;
        self.asked = false;
        self.held = None;
        self.loading = Some(Loading {
            number: self.requests,
            started: Instant::now(),
            wanted,
            cancel,
            tab,
        });
        self.requests
    }

    /// The user cancels the read of `wanted`: nothing reads it again before the next regular
    /// refresh, unless asked. What was read before stays.
    pub(super) fn cancel(&mut self, wanted: Wanted) {
        if let Some(loading) = &self.loading {
            loading.cancel.cancel();
        }
        self.asked = false;
        self.held = Some((wanted, Instant::now() + REFRESH));
    }

    /// The failure whose backoff (or the server's `Retry-After`) holds off reads, of every
    /// branch and pull request.
    pub(super) fn waiting(&self, now: Instant) -> Option<&Failure> {
        let waits = self.schedule.not_before.is_some_and(|t| now < t);
        self.schedule.failure.as_ref().filter(|_| waits)
    }

    /// Until when the user's cancellation holds off reads of `wanted`.
    pub(super) fn held(&self, wanted: &Wanted, now: Instant) -> Option<Instant> {
        self.held
            .as_ref()
            .filter(|(held, until)| held == wanted && now < *until)
            .map(|(_, until)| *until)
    }

    /// Forgets everything (the binding changed), except the read on its way: that is stopped,
    /// and the next one waits for it as always. The repository's analyzers aren't of the binding.
    pub(super) fn reset(&mut self) {
        if let Some(loading) = &self.loading {
            loading.cancel.cancel();
        }
        *self = Self {
            requests: self.requests,
            loading: self.loading.take(),
            tidied: self.tidied,
            tokens: self.tokens,
            external: std::mem::take(&mut self.external),
            ..Self::default()
        };
    }

    /// Takes the answer of read `number`; whether what is shown may have changed.
    pub(super) fn arrived(&mut self, number: u64, answer: Answer) -> bool {
        let Some(loading) = self.loading.take_if(|l| l.number == number) else {
            return false;
        };
        let stopped = loading.cancel.is_cancelled();
        let elsewhere = |(_, c): &(Query, String)| *c != loading.wanted.connection;
        if stopped && self.followed.as_ref().is_some_and(elsewhere) {
            // What the connection used before says is not about the one used now.
            return false;
        }
        let limit = match (&answer.result, &answer.report) {
            (Err(f @ Failure::RateLimited(_)), _) | (_, Some(Err(f @ Failure::RateLimited(_)))) => {
                Some(f.clone())
            }
            _ => None,
        };
        // A rate limit holds off the next read, whichever part of the read met it, also a
        // refresh that was asked for before it was known.
        if limit.is_some() {
            self.doubt_kept();
            self.asked = false;
        }
        let limited = limit.is_some();
        match limit {
            Some(limit) => self.schedule.answered(answer.at, &Err(limit)),
            None if stopped => {}
            None => self.schedule.answered(answer.at, &answer.result),
        }
        if stopped {
            // Its results are not wanted, but what it says of the connection counts: nothing
            // shown is confirmed any more.
            let told = limited || answer.refused();
            if told {
                self.doubt_kept();
                self.forget_refused(&answer);
                self.answer = None;
            }
            return told;
        }
        let changed = self
            .current(&answer.query, &answer.connection)
            .is_none_or(|old| old.result != answer.result || old.report != answer.report);
        self.remember(&answer);
        self.answer = Some(answer);
        changed
    }

    fn remember(&mut self, answer: &Answer) {
        let before = self
            .kept
            .iter()
            .position(|k| k.saved.connection == answer.connection && k.saved.query == answer.query)
            .map(|at| self.kept.remove(at));
        let kept = match &answer.result {
            // The server has no analysis (any more).
            Ok(observation) if !observation.pending && observation.analysis.is_none() => None,
            // The token was refused after the gate was read.
            Ok(_) if matches!(&answer.report, Some(Err(f)) if unreadable(f)) => None,
            Ok(observation) if !observation.pending => {
                let read = match &answer.report {
                    Some(Ok(report)) => Some(Arc::clone(report)).filter(|r| r.consistent),
                    Some(Err(failure)) if revoked(failure) => None,
                    // Findings of the same analysis stay known, also after a failed read.
                    _ => observation.analysis.as_ref().and_then(|analysis| {
                        before.and_then(|b| b.saved.report_of(analysis).cloned())
                    }),
                };
                Some(Kept {
                    saved: Arc::new(Saved::new(
                        answer.connection.clone(),
                        answer.query.clone(),
                        observation.clone(),
                        crate::git::now(),
                        read,
                    )),
                    answer: Some(answer.clone()),
                })
            }
            Err(failure) if revoked(failure) => None,
            _ => before.map(|b| Kept { answer: None, ..b }),
        };
        self.forget_refused(answer);
        if answer.result.is_err() {
            self.doubt_kept();
        }
        self.keep(kept);
    }

    /// Refused access is to the whole project, not to one branch: nothing of it stays known.
    fn forget_refused(&mut self, answer: &Answer) {
        if answer.refused() {
            self.kept.retain(|k| {
                k.saved.connection != answer.connection
                    || k.saved.query.project != answer.query.project
            });
        }
    }

    /// A server that fails for one branch confirms nothing about the others: their results are
    /// only the last known ones until they are read again.
    fn doubt_kept(&mut self) {
        for kept in &mut self.kept {
            kept.answer = None;
        }
    }

    fn keep(&mut self, kept: Option<Kept>) {
        self.kept.extend(kept);
        let excess = self.kept.len().saturating_sub(KEPT);
        self.kept.drain(..excess);
    }

    /// Takes results saved by an earlier run, unless something newer is known or the server has
    /// refused access. A server that failed otherwise before the disk answered changes nothing.
    pub(super) fn restore(&mut self, saved: Saved) {
        let answered = self
            .current(&saved.query, &saved.connection)
            .is_some_and(|a| a.result.is_ok() || a.refused());
        if !answered && self.known(&saved.query, &saved.connection).is_none() {
            self.keep(Some(Kept {
                saved: Arc::new(saved),
                answer: None,
            }));
        }
    }

    /// The last good results of exactly this query and connection, however old.
    pub(super) fn known(&self, query: &Query, connection: &str) -> Option<&Arc<Saved>> {
        self.kept
            .iter()
            .map(|k| &k.saved)
            .find(|s| &s.query == query && s.connection == connection)
    }

    /// The answer for exactly this query and connection; anything else is not shown. After a
    /// switch back to a branch, the answer it had, unless a read of it failed since.
    pub(super) fn current(&self, query: &Query, connection: &str) -> Option<&Answer> {
        self.answer
            .as_ref()
            .filter(|a| a.of(query, connection))
            .or_else(|| {
                self.kept
                    .iter()
                    .filter_map(|k| k.answer.as_ref())
                    .find(|a| a.of(query, connection))
            })
    }

    /// When the answer from before a switch back to `wanted` gets old; `None` when what is
    /// shown is the latest answer, which the schedule plans for.
    fn old_at(&self, wanted: &Wanted) -> Option<Instant> {
        let latest = self
            .answer
            .as_ref()
            .is_some_and(|a| a.of(&wanted.query, &wanted.connection));
        self.current(&wanted.query, &wanted.connection)
            .filter(|_| !latest)
            .map(|a| a.at + REFRESH)
    }

    /// Whether `wanted` has no answer yet, one asked at another HEAD, or one from before a
    /// switch that is older than the regular refresh.
    pub(super) fn outdated(&self, wanted: &Wanted, now: Instant) -> bool {
        self.current(&wanted.query, &wanted.connection)
            .is_none_or(|a| a.head != wanted.head)
            || self.old_at(wanted).is_some_and(|old| now >= old)
    }

    /// When to look again whether a read is due: at the next one planned, or when an answer
    /// from before a switch gets old, whichever is first, but never before a failure's wait
    /// ends.
    pub(super) fn next_look(&self, wanted: &Wanted) -> Option<Instant> {
        let next = [self.schedule.next, self.old_at(wanted)]
            .into_iter()
            .flatten()
            .min();
        next.max(self.schedule.not_before)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
