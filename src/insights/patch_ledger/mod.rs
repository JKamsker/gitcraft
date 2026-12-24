//! The patches a fork carries on purpose, written down (issue #173 item 16): each with why it is
//! there, its commit, the upstream issue or pull request, the test that guards it and where it
//! stands; and what Git says of each now: whether it is still on the fork's branch, whether
//! upstream may have it already, and whether it still applies on upstream.
//!
//! Every finding is said with its evidence, and none changes the ledger: a patch leaves it only
//! when the user removes it.

mod check;
mod signs;
mod store;
#[cfg(test)]
mod tests;

pub use check::{Applying, Checked, Conflict, Flag, Report, Standing, Upstream, check};
pub use signs::Sign;
#[cfg(test)]
use store::Ledger;
pub use store::{Change, Entry, Loaded, Status, change, load};
