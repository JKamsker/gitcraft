//! Which pull request the graph and the page are about (#194): the numbering of the page's
//! reads (an answer to an earlier one is dropped), the comparison whose exact endpoints the
//! forge is still being asked for, and the tip of a selected pull request, which may have no
//! ref here.

use std::sync::Arc;

use crate::git::Commit;

#[derive(Default)]
pub(in crate::repo) struct PrFocus {
    reads: u64,
    /// The comparison request (`Compare::request`) whose endpoints are on their way.
    resolving: Option<u64>,
    /// A selected pull request's tip, including one with no local or tracking ref.
    head: Option<Arc<Commit>>,
}

impl PrFocus {
    /// The newest read of the page (or its files): only its answers are taken.
    pub(in crate::repo) fn read(&self) -> u64 {
        self.reads
    }

    /// Numbers a new read; answers to the earlier ones are dropped from now on.
    pub(in crate::repo) fn next_read(&mut self) -> u64 {
        self.reads += 1;
        self.reads
    }

    /// The comparison `request` waits for the forge's own endpoints: nothing else reads it.
    pub(in crate::repo) fn resolves(&self, request: u64) -> bool {
        self.resolving == Some(request)
    }

    /// Another comparison takes over, or the answer was lost: the endpoints are not waited
    /// for any more. Whether they were.
    pub(in crate::repo) fn stop_resolving(&mut self) -> bool {
        self.resolving.take().is_some()
    }

    /// The forge is asked for the endpoints of the comparison `request`.
    pub(in crate::repo) fn resolve(&mut self, request: u64) {
        self.resolving = Some(request);
    }

    /// The endpoints asked for by `request` came (or failed).
    pub(super) fn resolved(&mut self, request: u64) {
        if self.resolves(request) {
            self.resolving = None;
        }
    }

    pub(super) fn head(&self) -> Option<&Arc<Commit>> {
        self.head.as_ref()
    }

    pub(in crate::repo) fn set_head(&mut self, head: Option<Arc<Commit>>) {
        self.head = head;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_superseded_comparisons_endpoints_do_not_end_the_newer_wait() {
        let mut focus = PrFocus::default();
        focus.resolve(1);
        focus.resolve(2);
        focus.resolved(1);
        assert!(focus.resolves(2) && !focus.resolves(1));
        assert!(focus.stop_resolving());
        assert!(!focus.stop_resolving());
    }

    #[test]
    fn each_read_retires_the_one_before() {
        let mut focus = PrFocus::default();
        let first = focus.next_read();
        assert_eq!(focus.read(), first);
        assert_ne!(focus.next_read(), first);
        assert_ne!(focus.read(), first);
    }
}
