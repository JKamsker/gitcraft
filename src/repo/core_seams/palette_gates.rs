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
