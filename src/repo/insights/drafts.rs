//! What the user wrote or ticked in a view and nothing holds yet. It is the tab's rather than the
//! page's, which closes when a commit or a diff is opened from it: shown again, the view goes on
//! with it.

use super::{cherry_plan, patch_ledger};

#[derive(Default)]
pub(crate) struct Drafts {
    /// The entry of the patch ledger being written.
    pub(super) patch: Option<patch_ledger::Form>,
    /// What the cherry-pick planner was asked, and what is ticked in it.
    pub(super) plan: cherry_plan::Choice,
}
