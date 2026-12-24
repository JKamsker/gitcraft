//! gitcraft's command line (`gitcraft log <file>`, `gitcraft blame <file>:<line>`…): reading
//! it ([`args`]) and making sense of it on disk ([`resolve`]).

pub mod args;
mod display;
pub use display::message as display_message;
pub mod link;
pub mod open_link;
pub mod resolve;

pub use args::{Command, Parsed, parse};
pub use resolve::{Resolved, Then};

use crate::repo::Action;

/// What the repository's tab does for `then`, once it has read the repository.
pub(crate) fn actions(then: Then) -> Vec<Action> {
    use crate::repo::file_view::FileTab;
    match then {
        Then::Nothing => Vec::new(),
        Then::History(path) => vec![Action::FileView(
            crate::repo::file_view::FileViewAct::Open {
                path,
                rev: None,
                tab: FileTab::History,
            },
        )],
        Then::Blame { path, line: None } => vec![Action::FileView(
            crate::repo::file_view::FileViewAct::Open {
                path,
                rev: None,
                tab: FileTab::Blame,
            },
        )],
        Then::Blame {
            path,
            line: Some(line),
        } => vec![Action::FileView(
            crate::repo::file_view::FileViewAct::BlameAt {
                path,
                rev: None,
                line: line as usize,
            },
        )],
        Then::FileAt {
            rev,
            path,
            line: None,
        } => vec![Action::FileView(
            crate::repo::file_view::FileViewAct::Open {
                path,
                rev,
                tab: FileTab::Blame,
            },
        )],
        Then::FileAt {
            rev,
            path,
            line: Some(line),
        } => vec![Action::FileView(
            crate::repo::file_view::FileViewAct::BlameAt {
                path,
                rev,
                line: line as usize,
            },
        )],
        Then::Commit(hash) => vec![Action::SelectHash(hash)],
        Then::PullRequest { number, remote } => vec![Action::OpenLinkedPr { number, remote }],
        Then::ClonedPullRequest(number) => vec![Action::OpenPr(number)],
        // Cloned first, or shown without a clone, by the window (see `app::launch`).
        Then::Clone(_) | Then::Review { .. } | Then::CloneToReview { .. } => Vec::new(),
        Then::Compare {
            base,
            base_label,
            target,
            target_label,
            since_fork,
        } => vec![Action::Compare {
            base,
            base_label,
            target: Some(target),
            target_label,
            captions: [None, None],
            since_fork,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_pr_keeps_its_remote_until_the_tab_opens_it() {
        for remote in ["origin", "upstream"] {
            let actions = actions(Then::PullRequest {
                number: 42,
                remote: remote.into(),
            });
            assert!(
                matches!(actions.as_slice(), [Action::OpenLinkedPr { number: 42, remote: name }] if name == remote)
            );
        }
        // In a clone just made, on the forge it finds by itself.
        assert!(matches!(
            actions(Then::ClonedPullRequest(42)).as_slice(),
            [Action::OpenPr(42)]
        ));
    }
}
