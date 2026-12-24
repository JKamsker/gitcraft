//! The tab's state types: operations and their undo, open diffs, comparisons, the commit search.

pub(super) use super::commit_search::Search;

use super::short;
use crate::git::{self, StatusFile};

/// Which diff the central area shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DiffKey {
    Commit {
        hash: String,
        path: String,
    },
    Work(StatusFile),
    /// A file from one commit to another, or to the working tree (`to: None`).
    Range {
        from: String,
        to: Option<String>,
        path: String,
    },
    /// A file of what the merge `hash` resolved: git's own merge of its parents against the
    /// one recorded (see [`crate::git::remerge`]). `old_path`: its name in git's merge;
    /// `conflicts`: what git said of the file's conflicts, as read with the whole merge (a
    /// conflict over several paths is said under one of them only).
    Remerge {
        hash: String,
        path: String,
        old_path: Option<String>,
        conflicts: Vec<String>,
    },
}

impl DiffKey {
    /// The file the diff is of.
    pub(super) fn path(&self) -> &str {
        match self {
            DiffKey::Commit { path, .. }
            | DiffKey::Range { path, .. }
            | DiffKey::Remerge { path, .. } => path,
            DiffKey::Work(file) => &file.path,
        }
    }

    /// Whether the diff can show its Markdown file rendered: not one of what a merge resolved,
    /// whose old side (git's own merge) was never written anywhere to render.
    pub(super) fn renders(&self) -> bool {
        super::diff::rendered::is_markdown(self.path()) && !matches!(self, DiffKey::Remerge { .. })
    }
}

/// Transient provenance for fixed comparison captions emitted by the review UI.
/// Raw labels remain the operation/data identity; unmarked user labels stay opaque.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CompareCaption {
    OriginalFix,
    AdaptedFix,
    BeforeTurn { number: u32 },
    Turn { number: u32, label: String },
    AfterTurn { number: u32 },
    Now,
    OriginalBranch { branch: String },
    CandidateBranch { branch: String },
}

impl CompareCaption {
    fn display(&self, raw: &str) -> String {
        let expected = match self {
            Self::OriginalFix => "Original fix".to_owned(),
            Self::AdaptedFix => "Adapted fix".to_owned(),
            Self::BeforeTurn { number } => format!("before turn {number}"),
            Self::Turn { number, label } => format!("turn {number}: {label}"),
            Self::AfterTurn { number } => format!("after turn {number}"),
            Self::Now => "now".to_owned(),
            Self::OriginalBranch { branch } => format!("original {branch}"),
            Self::CandidateBranch { branch } => format!("candidate {branch}"),
        };
        if raw != expected {
            return raw.to_owned();
        }
        match self {
            Self::OriginalFix => {
                crate::i18n::text("repo-workflows-review-label-original-fix-27d835").to_owned()
            }
            Self::AdaptedFix => {
                crate::i18n::text("repo-workflows-review-raw-adapted-fix-194525").to_owned()
            }
            Self::BeforeTurn { number } => crate::i18n::message(
                "repo-workflows-agents-turn-diff-dc601e7b",
                &[("turn-number-1", number.to_string().into())],
            ),
            Self::Turn { number, label } => crate::i18n::message(
                "repo-workflows-agents-turn-diff-9021b8b9",
                &[
                    ("turn-number-1", number.to_string().into()),
                    ("label", label.as_str().into()),
                ],
            ),
            Self::AfterTurn { number } => crate::i18n::message(
                "repo-workflows-agents-turn-chip-60c8b8ae",
                &[("turn-number-1", number.to_string().into())],
            ),
            Self::Now => crate::i18n::text("repo-workflows-agents-turn-chip-ed5eb9a3").to_owned(),
            Self::OriginalBranch { branch } => crate::i18n::message(
                "repo-workflows-repository_tools-show-507eaa08",
                &[("s-branch-1", branch.as_str().into())],
            ),
            Self::CandidateBranch { branch } => crate::i18n::message(
                "repo-workflows-repository_tools-show-7bd990ec",
                &[("s-branch-1", branch.as_str().into())],
            ),
        }
    }
}

/// Two points of history side by side in the right pane: a branch against another, a commit
/// against the working tree…
pub(crate) struct Compare {
    pub(super) base: String,
    pub(super) base_label: String,
    /// `None`: the working tree.
    pub(super) target: Option<String>,
    pub(super) target_label: String,
    pub(super) captions: [Option<CompareCaption>; 2],
    /// Only what the target changed since the two diverged (from their merge base), like a pull
    /// request shows it.
    pub(super) since_fork: bool,
    pub(super) data: Option<Result<CompareData, String>>,
    /// Numbers the requests, so an older answer doesn't replace a newer one.
    pub(super) request: u64,
}

pub(crate) struct CompareData {
    /// Where the diff starts: the base's commit, or the merge base.
    pub(super) from: String,
    /// The target's commit (`None`: the working tree).
    pub(super) to: Option<String>,
    pub(super) files: Vec<git::ChangedFile>,
    /// Commits only the base has, and only the target (HEAD for the working tree) has.
    pub(super) apart: (u32, u32),
}

impl Compare {
    pub(super) fn display_base_label(&self) -> String {
        self.captions[0].as_ref().map_or_else(
            || self.base_label.clone(),
            |kind| kind.display(&self.base_label),
        )
    }

    pub(super) fn display_target_label(&self) -> String {
        self.captions[1].as_ref().map_or_else(
            || self.target_label.clone(),
            |kind| kind.display(&self.target_label),
        )
    }

    /// How the comparison calls one of its two ends.
    pub(super) fn name_of(&self, rev: &str) -> Option<String> {
        let data = self.data.as_ref()?.as_ref().ok()?;
        if data.to.as_deref() == Some(rev) {
            Some(self.display_target_label())
        } else if data.from == rev && self.since_fork {
            Some(crate::i18n::message(
                "repo-core-3619",
                &[("rev", short(rev).to_string().into())],
            ))
        } else if data.from == rev {
            Some(self.display_base_label())
        } else {
            None
        }
    }
}

#[path = "core_seams/operation_state.rs"]
mod operation_state;
#[allow(unused_imports)]
pub(crate) use operation_state::*;
