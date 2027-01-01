//! Uncommitted changes, made the two commits the analyzers are asked about: exactly the two
//! sides the diff of them compares.

use std::path::Path;

use crate::agent::snapshot;
use crate::analysis::external::request::{self, Comparison};
use crate::analysis::external::{HeadKind, Revisions};
use crate::git::{self, uncommitted};

/// What `of` compares now. Uncommitted changes are written to the repository's objects, its
/// index, files and branches left alone; the same changes give the same commits.
pub(super) fn resolve(repo: &Path, of: &Comparison) -> Result<Revisions, String> {
    if let Some(revisions) = request::resolve(repo, of)? {
        return Ok(revisions);
    }
    // None before the first commit: HEAD names a branch without one.
    let checked_out = match git::resolve(repo, "HEAD") {
        Ok(head) => Some(head),
        Err(why) => {
            git::run(Some(repo), &["symbolic-ref", "-q", "HEAD"]).map_err(|_| why)?;
            None
        }
    };
    let checked_out = checked_out.as_deref();
    if let Comparison::Since(from) = of {
        let base = git::resolve(repo, from)?;
        let files = snapshot::take(repo)?;
        return Ok(Revisions {
            // On the base, so that committing some of the changes leaves it the same.
            head: uncommitted::commit(repo, &files, Some(&base))?,
            base: Some(base),
            kind: HeadKind::WorkingTree,
        });
    }
    let (staged, files) = snapshot::take_staged(repo, *of == Comparison::Unstaged)?;
    let Some(files) = files else {
        return Ok(Revisions {
            base: checked_out.map(str::to_owned),
            head: uncommitted::commit(repo, &staged, checked_out)?,
            kind: HeadKind::Staged,
        });
    };
    let nothing_staged = match checked_out {
        Some(head) => {
            let tree = format!("{head}^{{tree}}");
            git::run(Some(repo), &["rev-parse", "--verify", "-q", &tree])?.trim() == staged
        }
        None => git::run(Some(repo), &["ls-tree", &staged])?.is_empty(),
    };
    let base = match checked_out {
        _ if !nothing_staged => Some(uncommitted::commit(repo, &staged, checked_out)?),
        checked_out => checked_out.map(str::to_owned),
    };
    Ok(Revisions {
        head: uncommitted::commit(repo, &files, base.as_deref())?,
        base,
        kind: HeadKind::WorkingTree,
    })
}
