//! The page and its menu entries, headless: a name right-clicked in a real diff is followed at
//! the commit of the side it is on, and the answer is read, compared and opened.
mod places;

use super::*;
use crate::git::investigations::dossier::Seed;
use crate::git::investigations::symbols::navigate::Pair;
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{DiffKey, DiffView};
use egui::{Event, Modifiers, PointerButton};
use egui_kittest::{Harness, kittest::Queryable};
use std::time::{Duration, Instant};

type Outcome = Result<(), Box<dyn std::error::Error>>;

struct State {
    tab: RepoTab,
    /// What the page asked other views to open.
    opened: Vec<Seed>,
}

/// The tab's central area: the page when it is open, else the diff or the file.
fn harness(tab: RepoTab) -> Harness<'static, State> {
    let state = State {
        tab,
        opened: Vec::new(),
    };
    let mut styled = false;
    Harness::builder()
        .with_size([1000.0, 700.0])
        .build_ui_state(
            move |ui, state: &mut State| {
                if !styled {
                    crate::theme::install_fonts(ui.ctx());
                    egui_extras::install_image_loaders(ui.ctx());
                    styled = true;
                    return;
                }
                let mut acts = Vec::new();
                let jobs = state.tab.tx.cancel.clone();
                state.tab.symbols.navigation.poll(ui.ctx(), jobs, true);
                egui::CentralPanel::default().show(ui, |ui| {
                    if state.tab.symbols.open {
                        state.tab.symbol_biography_view(ui, &mut acts);
                    } else if state.tab.diff.is_some() {
                        state.tab.diff_view(ui, &mut acts);
                    } else if state.tab.file_view.is_some() {
                        state.tab.file_view(ui, &mut acts);
                    }
                });
                for act in acts {
                    match act {
                        Action::Symbols(act) => state.tab.symbol_act(act, ui.ctx()),
                        Action::OpenPinnedFileLine(seed) => state.opened.push(seed),
                        _ => {}
                    }
                }
                crate::a11y::end_frame(ui.ctx());
            },
            state,
        )
}

/// Runs frames until the search is in.
fn settle(harness: &mut Harness<'_, State>) -> Outcome {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        harness.step();
        let page = &harness.state().tab.symbols.navigation;
        if page.result.is_some() && !page.reader.busy() {
            harness.step();
            harness.step();
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the search never ended".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn answer(harness: &Harness<'_, State>) -> Result<Answer, String> {
    match &harness.state().tab.symbols.navigation.result {
        Some(result) => result.clone(),
        None => Err("no answer".into()),
    }
}

/// A commit that changes `total` in src/sums.rs and leaves its caller; (its parent, it).
fn change(repo: &TestRepo) -> Result<(String, String), Box<dyn std::error::Error>> {
    let write = |text: &str| std::fs::write(repo.path().join("sums.rs"), text);
    std::fs::write(
        repo.path().join("main.rs"),
        "fn main() {\n    total(1);\n}\n",
    )?;
    write("pub fn total(a: u32) -> u32 {\n    a\n}\n")?;
    repo.git(&["add", "-A"])?;
    repo.git(&["commit", "-q", "-m", "before"])?;
    let before = repo.tip("HEAD")?;
    write("pub fn total(a: u32, b: u32) -> u32 {\n    a + b\n}\n")?;
    repo.git(&["commit", "-q", "-a", "-m", "after"])?;
    let after = repo.tip("HEAD")?;
    write("the working tree: total total total\n")?;
    Ok((before, after))
}

fn asked(rev: &str, other: &str) -> Ask {
    Ask {
        name: "total".into(),
        rev: rev.into(),
        path: Some("sums.rs".into()),
        at: Some((1, 0)),
        other: Some((other.into(), "sums.rs".into())),
        old: false,
    }
}

fn tab(repo: &TestRepo) -> RepoTab {
    RepoTab::new_deferred(repo.path().to_path_buf(), &egui::Context::default())
}

#[test]
fn the_page_compares_swaps_lists_and_opens_at_the_pinned_commits() -> Outcome {
    let repo = TestRepo::new("symbol page")?;
    let (before, after) = change(&repo)?;
    let mut harness = harness(tab(&repo));
    let ctx = harness.ctx.clone();
    let find = SymbolAct::Find(asked("HEAD", "HEAD^"), Tab::Definitions);
    harness.state_mut().tab.symbol_act(find, &ctx);
    settle(&mut harness)?;
    let read = answer(&harness)?;
    assert_eq!((read.rev.as_str(), read.definitions.len()), (&*after, 1));
    // Which commit, on which side, and that the other one reads differently.
    harness.get_by_label(&format!(
        "After the change, at {}",
        crate::repo::short(&after)
    ));
    harness.get_by_label(&format!(
        "Reads differently at {}.",
        crate::repo::short(&before)
    ));
    harness.get_by_label("       − pub fn total(a: u32) -> u32 {");
    harness.get_by_label("     1 + pub fn total(a: u32, b: u32) -> u32 {");
    harness.get_by_label("Text").click();
    harness.run_steps(3);
    harness.get_by_label("     1   pub fn total(a: u32, b: u32) -> u32 {");
    assert!(
        harness
            .query_by_label("       − pub fn total(a: u32) -> u32 {")
            .is_none()
    );

    // The other definition opens at the other commit.
    harness
        .get_by_label(&format!("Open at {}", crate::repo::short(&before)))
        .click();
    harness.run_steps(3);
    let seed = |commit: &str, path: &str, line| Seed {
        commit: commit.into(),
        path: path.into(),
        line,
    };
    assert_eq!(harness.state().opened, [seed(&before, "sums.rs", 1)]);

    harness.get_by_label("References (1)").click();
    harness.run_steps(3);
    harness.get_by_label("Calls (1)");
    harness.get_by_label("main.rs:2").click();
    harness.run_steps(3);
    assert_eq!(harness.state().opened[1], seed(&after, "main.rs", 2));

    // The other side: the same diff, read from its old side.
    harness
        .get_by_label(&format!("Look at {}", crate::repo::short(&before)))
        .click();
    harness.run_steps(1);
    settle(&mut harness)?;
    assert_eq!(answer(&harness)?.rev, before);
    harness.get_by_label(&format!(
        "Before the change, at {}",
        crate::repo::short(&before)
    ));
    harness.get_by_label("Definitions (1)").click();
    harness.run_steps(3);
    harness.get_by_label("     1 − pub fn total(a: u32) -> u32 {");
    harness.get_by_label("       + pub fn total(a: u32, b: u32) -> u32 {");

    // Closed, it keeps its answer for the palette's entry.
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    assert!(!harness.state().tab.symbols.open);
    harness.state_mut().tab.symbol_act(SymbolAct::Open, &ctx);
    harness.run_steps(3);
    harness.get_by_label("Definitions (1)");
    Ok(())
}

#[test]
fn a_name_right_clicked_in_a_diff_is_followed_on_its_side() -> Outcome {
    let repo = TestRepo::new("symbol menu")?;
    let (before, after) = change(&repo)?;
    let key = DiffKey::Commit {
        hash: after.clone(),
        path: "sums.rs".into(),
    };
    let data = crate::repo::diff::load(repo.path(), &key, Default::default(), false)?;
    let mut tab = tab(&repo);
    let mut view = DiffView::new(key);
    view.data = Some(Ok(data));
    tab.diff = Some(view);
    let mut harness = harness(tab);
    harness.run_steps(4);
    let sides = [
        ("pub fn total(a: u32) -> u32 {", true),
        ("pub fn total(a: u32, b: u32) -> u32 {", false),
    ];
    for (line, old) in sides {
        // On the `t` of `total`.
        let ask = follow(&mut harness, line, 8, 0)?;
        assert_eq!((ask.old, ask.at), (old, Some((1, 0))));
        let (own, other) = if old {
            (&before, &after)
        } else {
            (&after, &before)
        };
        // Pinned: `after^` was asked for.
        assert_eq!(&ask.rev, own);
        assert_eq!(ask.other, Some((other.clone(), "sums.rs".into())));
        let read = answer(&harness)?;
        assert_eq!(&read.rev, own);
        assert!(matches!(
            read.other.ok_or("the other side")?.pairs.as_slice(),
            [Pair::Changed(_)]
        ));
        harness.get_by_label("Close").click();
        harness.run_steps(3);
    }
    Ok(())
}

/// Right-clicks at `pos`.
fn right_click(harness: &mut Harness<'_, State>, pos: egui::Pos2) {
    harness.event(Event::PointerMoved(pos));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.run_steps(3);
}

/// Follows `total` at character `at` of the `nth` line painted that reads `line`; what the
/// page then asked.
fn follow(
    harness: &mut Harness<'_, State>,
    line: &str,
    at: usize,
    nth: usize,
) -> Result<Ask, Box<dyn std::error::Error>> {
    let pos = position(harness, line, at, nth).ok_or("the line isn't painted")?;
    right_click(harness, pos);
    harness.get_by_label("Go to definition of “total”").click();
    harness.run_steps(2);
    settle(harness)?;
    let page = &harness.state().tab.symbols.navigation;
    Ok(page.ask.clone().ok_or("nothing asked")?)
}

/// Where character `at` of the line of code `text` is painted, the `nth` time from the left.
fn position(harness: &Harness<'_, State>, text: &str, at: usize, nth: usize) -> Option<egui::Pos2> {
    fn visit(shape: &egui::Shape, text: &str, at: usize) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                let cursor = egui::text::CCursor::new(at);
                Some(t.pos + t.galley.pos_from_cursor(cursor).center().to_vec2())
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| visit(s, text, at)),
            _ => None,
        }
    }
    let shapes = &harness.output().shapes;
    let mut found: Vec<_> = shapes
        .iter()
        .filter_map(|s| visit(&s.shape, text, at))
        .collect();
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    found.get(nth).copied()
}

#[test]
fn entries_say_why_a_name_cannot_be_followed() -> Outcome {
    let rev = "a".repeat(40);
    for (path, rev, picked, why) in [
        (
            "a.java",
            Some(&*rev),
            true,
            "can't be followed in this language",
        ),
        ("a.rs", None, true, "isn't in a commit"),
        ("a.rs", Some(&*rev), false, "Right-click a name"),
        ("a.rs", Some(&*rev), true, ""),
    ] {
        let mut harness = Harness::new_ui_state(
            |ui, acts: &mut Vec<Action>| {
                egui_extras::install_image_loaders(ui.ctx());
                let place = Place {
                    rev,
                    path,
                    other: None,
                    old: false,
                };
                let picked = picked.then(|| (3, "total".to_owned(), 1));
                items(ui, &place, picked, acts);
            },
            Vec::new(),
        );
        harness.run_steps(2);
        if why.is_empty() {
            harness.get_by_label_contains("Find references to").click();
            harness.run_steps(2);
            let [Action::Symbols(SymbolAct::Find(ask, Tab::References))] =
                harness.state().as_slice()
            else {
                return Err("nothing asked".into());
            };
            assert_eq!((&*ask.name, ask.at), ("total", Some((3, 1))));
        } else {
            harness.get_by_label("Go to definition").click();
            harness.get_by_label_contains(why);
            harness.run_steps(2);
            assert!(harness.state().is_empty());
        }
    }
    Ok(())
}

#[test]
fn the_character_clicked_picks_the_name_around_it() {
    let line = "let total = total(a);";
    assert_eq!(name_at("a.rs", line, 4), Some(("total".into(), 0)));
    assert_eq!(name_at("a.rs", line, 12), Some(("total".into(), 1)));
    // Past the middle of its last letter.
    assert_eq!(name_at("a.rs", line, 17), Some(("total".into(), 1)));
    assert_eq!(name_at("a.rs", line, 11), None);
}

/// Whether Escape asks to close the page.
fn closes(tab: &mut RepoTab, ctx: &egui::Context) -> bool {
    let mut acts = Vec::new();
    let input = egui::RawInput {
        events: vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    ctx.run_ui(input, |ui| tab.shortcuts(ui.ctx(), &mut acts))
        .textures_delta
        .clear();
    acts.iter()
        .any(|act| matches!(act, Action::Symbols(SymbolAct::Close)))
}

#[test]
fn escape_closes_the_page_only_while_it_is_shown() -> Outcome {
    let repo = TestRepo::new("symbol escape")?;
    change(&repo)?;
    let mut tab = tab(&repo);
    let ctx = egui::Context::default();
    assert!(!closes(&mut tab, &ctx));
    tab.symbol_act(SymbolAct::Open, &egui::Context::default());
    assert!(tab.symbols.open && closes(&mut tab, &ctx));
    tab.symbol_act(SymbolAct::Close, &egui::Context::default());
    assert!(!tab.symbols.open && !closes(&mut tab, &ctx));
    Ok(())
}

#[test]
fn a_branch_is_read_again_but_a_commit_is_not() -> Outcome {
    let repo = TestRepo::new("symbol again")?;
    let (before, after) = change(&repo)?;
    let mut harness = harness(tab(&repo));
    let ctx = harness.ctx.clone();
    for (ask, again) in [
        (asked("HEAD", "HEAD^"), true),
        (asked(&after, &format!("{after}^")), false),
        (asked(&after, &before), false),
    ] {
        for first in [true, false] {
            let find = SymbolAct::Find(ask.clone(), Tab::References);
            harness.state_mut().tab.symbol_act(find, &ctx);
            let reads = harness.state().tab.symbols.navigation.result.is_none();
            assert!(first || reads == again, "{ask:?}");
            settle(&mut harness)?;
        }
    }
    Ok(())
}

#[test]
fn a_menu_opened_later_is_about_no_click_before() {
    let ctx = egui::Context::default();
    let frame = |show: bool| {
        let mut found = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            if show {
                found = pointed(ui, 3..=3, "a.rs");
            }
        })
        .textures_delta
        .clear();
        found
    };
    ctx.run_ui(egui::RawInput::default(), |ui| point(ui, 3, 0, "total"))
        .textures_delta
        .clear();
    // As long as the menu stays open.
    for _ in 0..6 {
        assert_eq!(frame(true), Some((3, "total".to_owned(), 0)));
    }
    for _ in 0..4 {
        frame(false);
    }
    assert_eq!(frame(true), None);
}
