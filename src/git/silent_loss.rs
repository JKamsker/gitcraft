//! What git would lose without a word, refused before it runs: an ignored file a reset puts a
//! commit's own over, what only the index has when it resets that, and commits only a worktree
//! being removed holds.

mod reset;
mod staged;
mod worktree;

use std::path::Path;

/// Refuses `ops`, the steps of an operation in the repository at `repo`, when git would lose
/// something by them silently. `ahead` of them all: refused only once it is a step's turn, they
/// would be left half done. What can't be told before then is for when it is.
pub(crate) fn check_silent_loss(
    repo: &Path,
    ops: &[Vec<String>],
    ahead: bool,
) -> Result<(), String> {
    let mut checkout = None;
    for op in ops {
        if let [checkout_, flag, target, end] = op.as_slice()
            && checkout_ == "checkout"
            && flag == "--no-overwrite-ignore"
            && end == "--"
        {
            checkout = Some(target.as_str());
        }
        if !ahead || reset::known_ahead(op) {
            reset::check(repo, op, checkout)?;
        }
        // The steps before it can commit or put away what is staged.
        if !ahead {
            staged::check(repo, op)?;
        }
        worktree::check(repo, op)?;
    }
    Ok(())
}
