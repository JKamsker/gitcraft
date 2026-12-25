//! Command-palette contributions owned by this feature.
use crate::keymap::{Command, label};
use crate::repo::{Action, pull::PullMode};

use crate::repo::actions::PaletteContribution;

/// Fetching, pulling (each way) and pushing, as the palette's first entries.
pub(in crate::repo) fn commands(for_review: bool) -> Vec<PaletteContribution> {
    let entry = |label: &str, action| (label.into(), "remote".into(), action);
    let mut items = vec![
        entry("Fetch", Action::Fetch),
        entry("Pull", Action::Pull),
        entry(
            if for_review {
                "Push for review"
            } else {
                "Push"
            },
            Action::Push,
        ),
    ];
    items.extend(PullMode::ALL.map(|mode| entry(mode.label(), Action::PullWith(mode))));
    if !for_review {
        items.push(entry("Sync (pull, then push)", Action::Sync));
    }
    items
}

pub(in crate::repo) fn items(ctx: &egui::Context, for_review: bool) -> Vec<PaletteContribution> {
    let mut items = vec![
        ("Fetch".into(), label(ctx, Command::Fetch), Action::Fetch),
        ("Pull".into(), label(ctx, Command::Pull), Action::Pull),
        (
            if for_review {
                "Push for review"
            } else {
                "Push"
            }
            .into(),
            label(ctx, Command::Push),
            Action::Push,
        ),
        (
            "Sync (pull, then push)".into(),
            "remote".into(),
            Action::Sync,
        ),
        (
            if for_review {
                "Push for review, skipping hooks"
            } else {
                "Push, skipping hooks"
            }
            .into(),
            "--no-verify".into(),
            Action::PushSkippingHooks,
        ),
    ];
    if for_review {
        items.retain(|(_, _, action)| !matches!(action, Action::Sync));
    }
    items.extend(
        PullMode::ALL.map(|mode| (mode.label().into(), "remote".into(), Action::PullWith(mode))),
    );
    items
}
