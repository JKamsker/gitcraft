//! What the ledger's findings are called, and the sentences that say their evidence.

use crate::git;
use crate::i18n::{message, text};
use crate::insights::cherry_plan::Brief;
use crate::insights::patch_ledger::{Applying, Checked, Flag, Sign, Standing, Status};
use crate::repo::short;

pub(super) fn status_word(status: Status) -> &'static str {
    text(match status {
        Status::Carried => "patch-ledger-status-carried",
        Status::Proposed => "patch-ledger-status-proposed",
        Status::Upstreamed => "patch-ledger-status-upstreamed",
        Status::Retired => "patch-ledger-status-retired",
    })
}

pub(super) fn flag_word(flag: Flag) -> &'static str {
    text(match flag {
        Flag::PossiblyUpstreamed => "patch-ledger-flag-upstreamed",
        Flag::Conflicts => "patch-ledger-flag-conflicts",
        Flag::NotOnBranch => "patch-ledger-flag-missing",
        Flag::PossiblyReverted => "patch-ledger-flag-reverted",
        Flag::StillOnBranch => "patch-ledger-flag-still",
    })
}

/// A sentence, and the commit it is about.
pub(super) type Said<'a> = (String, Option<&'a Brief>);

pub(super) fn standing<'a>(found: &'a Checked, branch: &str) -> Said<'a> {
    let branch = git::short_ref(branch);
    let plain = |id: &str| message(id, &[("branch", branch.into())]);
    let about = |id: &str, commit: &Brief| {
        let args = [
            ("branch", branch.into()),
            ("commit", short(&commit.hash).into()),
        ];
        message(id, &args)
    };
    match &found.standing {
        Standing::Missing => (text("patch-ledger-gone").to_owned(), None),
        Standing::On => (plain("patch-ledger-on"), None),
        Standing::Rewritten(now) => (about("patch-ledger-rewritten", now), Some(now)),
        Standing::Off { alike: None } => (plain("patch-ledger-off"), None),
        Standing::Off { alike: Some(c) } => (about("patch-ledger-off-alike", c), Some(c)),
    }
}

pub(super) fn sign<'a>(sign: &'a Sign, upstream: &str) -> Said<'a> {
    let id = match sign {
        Sign::Contains => "patch-ledger-sign-contains",
        Sign::Same(_) => "patch-ledger-sign-same",
        Sign::NamesCommit(_) => "patch-ledger-sign-commit",
        Sign::NamesRequest(_) => "patch-ledger-sign-request",
        Sign::SameTitle(_) => "patch-ledger-sign-title",
        Sign::NothingLeft => "patch-ledger-sign-nothing",
        Sign::TakenBack { .. } => "patch-ledger-sign-back",
    };
    let commit = sign.commit();
    let hash = commit.map_or("", |c| short(&c.hash));
    let args = [
        ("upstream", git::short_ref(upstream).into()),
        ("commit", hash.into()),
    ];
    (message(id, &args), commit)
}

pub(super) fn applying(applying: &Applying, upstream: &str) -> String {
    let upstream = git::short_ref(upstream);
    let on = |id: &str| message(id, &[("upstream", upstream.into())]);
    match applying {
        Applying::Clean => on("patch-ledger-applies"),
        Applying::AfterEarlier => on("patch-ledger-applies-after"),
        Applying::Conflicts(files) => message(
            "patch-ledger-conflicts",
            &[("upstream", upstream.into()), ("count", files.len().into())],
        ),
        Applying::Unsure(why) => message("patch-ledger-unsure", &[("why", why.as_str().into())]),
    }
}
