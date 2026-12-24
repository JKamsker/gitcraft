//! The contributions that apply only in some repositories keep their slots: the snapshot's
//! contexts leave most of these gates closed.
use super::*;
use crate::repo::conflict::rerere::Setup;

fn labels(tab: &RepoTab, ctx: &egui::Context) -> Vec<String> {
    tab.additional_palette_items(ctx)
        .into_iter()
        .map(|(label, _, _)| label)
        .collect()
}

fn gated_tab(ctx: &egui::Context, open: bool) -> RepoTab {
    let mut tab = RepoTab::new_deferred("/recording-only/palette-gates".into(), ctx);
    tab.refs.head = "a".repeat(40);
    tab.refs.current = Some(if open { "hotfix/1.2.1" } else { "main" }.into());
    tab.lfs = open;
    if open {
        tab.rerere.setup = Some(Setup {
            on: true,
            stages: false,
        });
        tab.submodules = vec![crate::git::Submodule {
            path: "vendor/lib".into(),
            ..Default::default()
        }];
    }
    tab
}

#[test]
fn gated_contributions_keep_their_slots() {
    let ctx = egui::Context::default();
    let names = labels(&gated_tab(&ctx, true), &ctx);
    let ordered = [
        "Repository doctor",
        "Start agent task\u{2026}",
        "Bake-off: compare attempts\u{2026}",
        "Agent turns: save each turn in this worktree",
        "Worktree setup\u{2026}",
        "What a package will publish",
        "Open in editor",
        "Stop remembering conflict resolutions (rerere)",
        "Update submodules",
        "LFS: Fetch",
        "LFS: Pull",
        "LFS: Locks\u{2026}",
        "LFS: Storage\u{2026}",
        "Start work from an issue\u{2026}",
        "Finish hotfix\u{2026}",
        "Cut release\u{2026}",
        "Create branch",
        "Create tag",
    ];
    let positions: Vec<_> = ordered
        .iter()
        .map(|name| names.iter().position(|found| found == name))
        .collect();
    assert!(
        positions.iter().all(Option::is_some),
        "missing contribution: {names:#?}"
    );
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "changed composition order: {names:#?}"
    );
}

#[test]
fn gated_contributions_run_their_intents() {
    use crate::repo::conflict::rerere::RerereAct;
    let ctx = egui::Context::default();
    let mut tab = gated_tab(&ctx, true);
    let action = |tab: &RepoTab, name: &str| {
        tab.additional_palette_items(&ctx)
            .into_iter()
            .find(|(label, _, _)| label == name)
            .map(|(_, _, action)| action)
    };
    let stop = action(&tab, "Stop remembering conflict resolutions (rerere)");
    assert!(matches!(
        stop,
        Some(Action::Rerere(RerereAct::SetEnabled(false)))
    ));
    tab.rerere.setup = Some(Setup::default());
    let start = action(&tab, "Remember conflict resolutions (rerere)");
    assert!(matches!(
        start,
        Some(Action::Rerere(RerereAct::SetEnabled(true)))
    ));
    assert!(matches!(
        action(&tab, "Finish hotfix\u{2026}"),
        Some(Action::Hotfix(crate::repo::hotfix::HotfixAct::OpenFinish))
    ));
    assert!(matches!(
        action(&tab, "Cut release\u{2026}"),
        Some(Action::Release(crate::repo::release::ReleaseAct::Open(head))) if head == tab.refs.head
    ));
    assert!(matches!(
        action(&tab, "LFS: Fetch"),
        Some(Action::Ops { label, ops: steps, refresh: Refresh::All })
            if label == "LFS: Fetch"
                && format!("{steps:?}") == format!("{:?}", crate::repo::operations::git_op(&["lfs", "fetch"]))
    ));
}

#[test]
fn closed_gates_offer_nothing() {
    let ctx = egui::Context::default();
    let mut tab = gated_tab(&ctx, false);
    let names = labels(&tab, &ctx);
    for gated in [
        "Stop remembering conflict resolutions (rerere)",
        "Remember conflict resolutions (rerere)",
        "Update submodules",
        "LFS: Fetch",
        "LFS: Locks\u{2026}",
        "LFS: Storage\u{2026}",
        "Finish hotfix\u{2026}",
        "Check CODEOWNERS",
        "Unity: Set-up\u{2026}",
        "Show CI for HEAD",
    ] {
        assert!(!names.iter().any(|n| n == gated), "{gated} offered");
    }
    tab.rerere.setup = Some(Setup::default());
    assert!(labels(&tab, &ctx).contains(&"Remember conflict resolutions (rerere)".to_owned()));
    tab.refs.head.clear();
    let names = labels(&tab, &ctx);
    for gated in ["Cut release\u{2026}", "Create branch", "Create tag"] {
        assert!(!names.iter().any(|n| n == gated), "{gated} offered");
    }
}

/// The same gates among the everyday commands, where these entries are shown: dropped from
/// there, they would only move down to their slot of `additional_palette_items`.
#[test]
fn gated_everyday_commands_keep_their_slots() {
    let ctx = egui::Context::default();
    let mut tab = gated_tab(&ctx, true);
    tab.remotes = vec![crate::git::Remote {
        name: "origin".into(),
        url: "https://github.com/o/r.git".into(),
    }];
    tab.forge_remotes = vec![(
        "origin".into(),
        crate::forge::Hosting {
            forge: crate::forge::Forge::GitHub,
            host: "github.com".into(),
            path: "o/r".into(),
            web: "https://github.com".into(),
        },
    )];
    crate::repo::messages::record_jobs(|| tab.take_forge_selection(false, &ctx));
    let items = tab.palette_items(&ctx);
    let ordered = [
        "Open in editor",
        "Open in browser",
        "Update submodules",
        "LFS: Fetch",
        "Run Actions locally\u{2026}",
        "Show CI for HEAD",
        "Create branch\u{2026}",
    ];
    let positions: Vec<_> = ordered
        .iter()
        .map(|name| items.iter().position(|item| item.key == *name))
        .collect();
    assert!(
        positions.iter().all(Option::is_some) && positions.is_sorted(),
        "{positions:?} of {:#?}",
        items.iter().map(|item| &item.key).collect::<Vec<_>>()
    );
}

/// An entry two lists contribute is offered once, in German as in English.
#[test]
fn german_offers_no_entry_twice() {
    let ctx = egui::Context::default();
    let tab = gated_tab(&ctx, true);
    let english = tab.palette_items(&ctx).len();
    crate::i18n::set_language("de");
    let german: Vec<String> = tab
        .palette_items(&ctx)
        .into_iter()
        .map(|item| item.label)
        .collect();
    crate::i18n::set_language("en-US");
    assert_eq!(german.len(), english, "{german:#?}");
}
