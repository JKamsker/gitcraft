//! Opening a worktree: at once, or when the operation that makes it is done (#194).

use std::path::PathBuf;

use crate::repo::{OpenRequest, RepoTab};

impl RepoTab {
    /// Asks the app to open the worktree at `path`.
    pub(in crate::repo) fn open_worktree(&mut self, path: PathBuf) {
        self.open_request = Some(OpenRequest::Worktree(path));
    }

    /// Opens the worktree at `path` once the operation labelled `label`, which makes it, is
    /// done. It isn't opened if that fails or is cancelled.
    pub(in crate::repo) fn open_worktree_after(&mut self, label: &str, path: PathBuf) {
        self.open_when_done = Some((label.to_owned(), path));
    }

    /// The operation labelled `label` ended: opens the worktree it was to make, when it did.
    pub(in crate::repo) fn worktree_op_ended(&mut self, label: &str, done: bool) {
        if let Some((_, path)) = self.open_when_done.take_if(|(l, _)| l == label)
            && done
        {
            self.open_worktree(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the operation that makes the worktree opens it, and only when it is done.
    #[test]
    fn a_worktree_opens_only_after_the_operation_that_makes_it() {
        let mut tab = RepoTab::new_deferred("/nonexistent/open".into(), &Default::default());
        let path = PathBuf::from("/nonexistent/open.wt");
        tab.open_worktree_after("Make it", path.clone());
        tab.worktree_op_ended("Fetch", true);
        assert!(tab.open_request.is_none() && tab.open_when_done.is_some());
        tab.worktree_op_ended("Make it", false);
        assert!(tab.open_request.is_none() && tab.open_when_done.is_none());

        tab.open_worktree_after("Make it", path.clone());
        tab.worktree_op_ended("Make it", true);
        assert!(matches!(&tab.open_request, Some(OpenRequest::Worktree(p)) if *p == path));
        assert!(tab.open_when_done.is_none());
    }
}
