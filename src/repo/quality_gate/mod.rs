//! The SonarQube quality gate of the checked-out branch or its pull request (issue #203,
//! slice 1): read in the background, re-evaluated against HEAD on every frame so that a moved
//! HEAD turns a result stale at once. Read-only; never sends repository contents. Slice 2 adds
//! the new-code metrics and findings of the same analysis, read in the same background job;
//! slice 3 places those findings in the diff's gutter (`overlay`) and opens a finding's file
//! at its line. The repository's own analyzers are here too (`external`, issue #173 item 17).

mod binding;
mod chip;
mod external;
#[cfg(test)]
mod fake_server;
mod new_code;
mod overlay;
#[cfg(test)]
mod performance_tests;
#[cfg(test)]
mod popup_tests;
mod read;
#[cfg(test)]
mod refresh_tests;
mod schedule;
mod state;
#[cfg(test)]
mod tab_tests;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use super::messages::spawn_selection;
use super::{Msg, RepoTab};
use crate::analysis::cache::Store;
use crate::analysis::gate::Verdict;
use crate::analysis::sonar::Account;
use crate::analysis::{Failure, Query};
use binding::Binding;
use read::{Answer, Request, Wanted, read, server};

pub(super) use state::State;

/// How often a paused network (offline, metered) is looked at again.
const PAUSED_POLL: Duration = Duration::from_secs(30);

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

/// Whose results these are: the connection `identity` as the profile's saved token reads it.
/// Another profile's token may not see the same projects, so results are never shared.
fn reader(identity: &str, account: &Account) -> String {
    serde_json::json!([identity, account.secret_ref]).to_string()
}

/// Whether `binding` was made for the connection of the profile in use.
fn bound_here(binding: &Binding) -> bool {
    binding.connection == crate::connections::current().choices.sonar.identity()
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
        let connection = reader(&account.identity(), &account);
        Ok((binding, query, connection))
    }

    fn quality_gate_badge(&self, ctx: &egui::Context) -> Option<Badge> {
        let (binding, query, connection) = match self.gate_context(ctx) {
            Ok(found) => found,
            Err(badge) => return badge,
        };
        if !bound_here(&binding) {
            return Some(Badge::Failed(Failure::BindingMismatch));
        }
        let head = Some(self.refs.head.as_str()).filter(|h| !h.is_empty());
        let wanted = self.gate_wanted(query, connection);
        let gate = &self.quality_gate;
        Some(match gate.current(&wanted.query, &wanted.connection) {
            None if gate.reading() => Badge::Checking,
            None if gate.held(&wanted, Instant::now()).is_some() => {
                Badge::Failed(Failure::Cancelled)
            }
            None if gate.loading.is_none() && !crate::network::background_may_run() => {
                Badge::Failed(Failure::Offline)
            }
            // Nothing is read before the backoff or the server's `Retry-After` ends, not for
            // this branch either.
            None => match gate.waiting(Instant::now()) {
                Some(Failure::RateLimited(_)) => Badge::Failed(Failure::RateLimited(None)),
                Some(failure) => Badge::Failed(failure.clone()),
                None => Badge::Checking,
            },
            Some(Answer { result: Err(f), .. }) => Badge::Failed(f.clone()),
            Some(Answer { result: Ok(o), .. }) => {
                Badge::Verdict(crate::analysis::gate::evaluate(o, head))
            }
        })
    }

    /// What the checkout wants to know: `query` over `connection`, at HEAD.
    fn gate_wanted(&self, query: Query, connection: String) -> Wanted {
        Wanted {
            query,
            connection,
            head: self.refs.head.clone(),
        }
    }

    /// Starts a read when one is due and allowed, and stops one the checkout has moved on
    /// from; called while the toolbar is painted.
    fn poll_quality_gate(&mut self, ctx: &egui::Context, asked: bool) {
        let wanted = match self.gate_context(ctx) {
            Ok((binding, query, connection)) if bound_here(&binding) => {
                Some(self.gate_wanted(query, connection))
            }
            _ => None,
        };
        let tokens = Store::tokens();
        if std::mem::replace(&mut self.quality_gate.tokens, tokens) != tokens {
            // Another token may not see what the one before saw.
            self.quality_gate.reset();
            self.gate_target_changed();
        }
        let target = wanted.as_ref().map(|w| (&w.query, w.connection.as_str()));
        if self.quality_gate.follow(target) {
            // Marks of another branch's analysis must not stay, not even of the same commit.
            self.gate_target_changed();
            self.restore_quality_gate(ctx, wanted.as_ref());
        }
        if !std::mem::replace(&mut self.quality_gate.tidied, true) {
            // Also without a connection or binding: results nobody reads any more expire.
            let store = Store::user();
            if store.keeps() {
                // Lost, it is done the next time a tab opens.
                self.then_or(ctx, false, |_| (), move || store.tidy(), |_, (), _| {});
            }
        }
        if self.quality_gate.give_up_lost() {
            self.gate_answer_changed();
        }
        let free = self.quality_gate.slot(wanted.as_ref());
        let Some(wanted) = wanted else {
            self.quality_gate.asked = false;
            return;
        };
        let asked = asked || self.quality_gate.asked;
        let allowed = if asked {
            crate::network::refused().is_none()
        } else {
            crate::network::background_may_run()
        };
        self.quality_gate.ask(asked && allowed);
        if !free {
            return;
        }
        if !allowed {
            // Offline or metered: looked at again later, without repainting every frame.
            ctx.request_repaint_after(PAUSED_POLL);
            return;
        }
        let gate = &self.quality_gate;
        let now = Instant::now();
        let held = gate.held(&wanted, now).filter(|_| !asked);
        let stale = gate.outdated(&wanted, now);
        if held.is_some() || !gate.schedule.due(now, asked, stale) {
            if let Some(next) = held.or_else(|| gate.next_look(&wanted)) {
                ctx.request_repaint_after(next.saturating_duration_since(now));
            }
            return;
        }
        self.read_quality_gate(ctx, wanted, asked);
    }

    /// Looks for results of an earlier run on this computer, to show as the last known ones
    /// until the server answers.
    fn restore_quality_gate(&self, ctx: &egui::Context, wanted: Option<&Wanted>) {
        let store = Store::user();
        let Some(Wanted {
            query, connection, ..
        }) = wanted.filter(|w| {
            store.keeps() && self.quality_gate.known(&w.query, &w.connection).is_none()
        })
        else {
            return;
        };
        let (query, connection) = (query.clone(), connection.clone());
        let tokens = Store::tokens();
        // Lost, there is nothing to show before the server answers, as without a saved result.
        self.then_or(
            ctx,
            false,
            |_| None,
            move || store.load(&connection, &query),
            move |tab, saved, _| {
                if let Some(saved) = saved
                    && tokens == Store::tokens()
                {
                    tab.quality_gate.restore(saved);
                }
            },
        );
    }

    fn read_quality_gate(&mut self, ctx: &egui::Context, wanted: Wanted, asked: bool) {
        // Ends with the tab, and before that when it is cancelled or the checkout moves on.
        let tab = self.tx.cancel.clone();
        let cancel = tab.child();
        let number = self.quality_gate.start(wanted.clone(), cancel.clone(), tab);
        let known = self
            .quality_gate
            .known(&wanted.query, &wanted.connection)
            .cloned();
        let lost = wanted.clone();
        let failed = move |_: String| Answer::failed(lost, Failure::Busy);
        let request = Request {
            wanted,
            asked,
            known,
            store: Store::user(),
        };
        self.then_or(
            ctx,
            false,
            failed,
            move || {
                crate::tasks::with_cancellation(cancel, || {
                    read(server(), request, crate::git::now())
                })
            },
            move |tab, answer, _| {
                if tab.quality_gate.arrived(number, answer) {
                    tab.gate_answer_changed();
                }
            },
        );
    }

    /// The user stops the read on its way; the last answer stays.
    fn cancel_quality_gate(&mut self, ctx: &egui::Context) {
        if let Ok((_, query, connection)) = self.gate_context(ctx) {
            let wanted = self.gate_wanted(query, connection);
            self.quality_gate.cancel(wanted);
            self.gate_answer_changed();
        }
    }

    /// The binding `old` was removed or replaced: what was read for it goes, also from this
    /// computer.
    fn forget_quality_gate(&mut self, ctx: &egui::Context, old: Binding) {
        self.quality_gate.reset();
        self.gate_target_changed();
        let store = Store::user();
        let connection = reader(
            &old.connection,
            &crate::connections::current().choices.sonar,
        );
        if store.keeps() {
            // Also when the tab is closed before a worker gets to it.
            let cancel = crate::tasks::Cancellation::default();
            spawn_selection(&self.tx, ctx, cancel, false, Msg::JobPanicked, move || {
                store.forget_project(&connection, &old.project);
                Msg::Then(Box::new(|_, _| {}))
            });
        }
    }
}
