//! Where secrets may be in what a packet would hold: places only, never the text itself. It
//! knows common patterns (as the check before a push does), so finding nothing proves nothing.

use std::collections::HashSet;

use crate::pull_request::PrDetails;
use crate::push_preflight::secret_lines;
use crate::repo::diff::Kind;

use super::discussion;
use super::read::FilePatch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Finding {
    /// The title, the description, the commits or the checks.
    About,
    /// Something said, by its key (see `Item::key`).
    Said { key: String, author: String },
    /// A line of a file, `old` when it was removed; the name itself without a line.
    File {
        path: String,
        line: Option<u32>,
        old: bool,
    },
}

impl Finding {
    /// Whether it is in a packet without the discussions `left_out`.
    pub fn is_in(&self, left_out: &HashSet<String>) -> bool {
        match self {
            Finding::Said { key, .. } => !left_out.contains(key),
            Finding::About | Finding::File { .. } => true,
        }
    }

    /// Where it is, in words.
    pub fn place(&self) -> String {
        match self {
            Finding::About => crate::i18n::text("review-packet-secret-about").to_owned(),
            Finding::Said { author, .. } => crate::i18n::message(
                "review-packet-secret-said",
                &[("author", author.clone().into())],
            ),
            Finding::File {
                path, line: None, ..
            } => path.clone(),
            Finding::File {
                path,
                line: Some(line),
                old,
            } => crate::i18n::message(
                "review-packet-secret-line",
                &[
                    ("path", path.clone().into()),
                    ("line", line.to_string().into()),
                    ("old", if *old { "yes" } else { "no" }.into()),
                ],
            ),
        }
    }
}

pub(super) fn findings(details: &PrDetails, patches: &[FilePatch]) -> Vec<Finding> {
    let mut found = Vec::new();
    if about(details).any(suspicious) {
        found.push(Finding::About);
    }
    for item in discussion::items(details) {
        if item.written().any(suspicious) {
            found.push(Finding::Said {
                key: item.key(),
                author: item.author().to_owned(),
            });
        }
    }
    for patch in patches {
        in_file(patch, &mut found);
    }
    found
}

fn suspicious(text: &str) -> bool {
    secret_lines(text).next().is_some()
}

/// The texts of a packet that are no discussion and no file.
fn about(details: &PrDetails) -> impl Iterator<Item = &str> {
    let checks = details
        .checks
        .iter()
        .flat_map(|check| [&check.name, &check.detail, &check.url]);
    let commits = details
        .commits
        .iter()
        .flat_map(|commit| [&commit.headline, &commit.author]);
    let own = [
        &details.title,
        &details.body,
        &details.author,
        &details.head_branch,
        &details.base_branch,
        &details.url,
    ];
    own.into_iter()
        .chain(&details.labels)
        .chain(checks)
        .chain(commits)
        .map(String::as_str)
}

fn in_file(patch: &FilePatch, found: &mut Vec<Finding>) {
    let path = &patch.file.path;
    if suspicious(path) || patch.file.old_path.as_deref().is_some_and(suspicious) {
        found.push(Finding::File {
            path: path.clone(),
            line: None,
            old: false,
        });
    }
    for line in &patch.lines {
        // A hunk's header repeats a line of the file above it.
        if line.kind != Kind::Meta && suspicious(&line.text) {
            found.push(Finding::File {
                path: path.clone(),
                line: line.new.or(line.old),
                old: line.kind == Kind::Del,
            });
        }
    }
}
