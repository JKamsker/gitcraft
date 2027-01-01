//! Every place a name can be followed from, and what the page keeps, says and leaves alone.
use super::*;
use crate::repo::file_view::{FileTab, FileView, load_blame};

const KEPT: &str = "pub fn padding() { total(1); }";

/// `total` changed in a file that got another name; (the commit before, the one after).
fn renamed(repo: &TestRepo) -> Result<(String, String), Box<dyn std::error::Error>> {
    let filler = "pub fn filler() -> &'static str { \"so that git sees a rename\" }";
    let write = |path: &str, body: &str| {
        let text = format!("{KEPT}\n{filler}\npub fn total(a: u32) {body}\n");
        std::fs::write(repo.path().join(path), text)
    };
    write("old.rs", "{}")?;
    repo.git(&["add", "-A"])?;
    repo.git(&["commit", "-q", "-m", "before"])?;
    let before = repo.tip("HEAD")?;
    repo.git(&["mv", "old.rs", "new.rs"])?;
    write("new.rs", "{ a; }")?;
    repo.git(&["commit", "-q", "-a", "-m", "after"])?;
    Ok((before, repo.tip("HEAD")?))
}

fn shown(repo: &TestRepo, hash: &str, path: &str) -> Result<RepoTab, String> {
    let key = DiffKey::Commit {
        hash: hash.into(),
        path: path.into(),
    };
    let data = crate::repo::diff::load(repo.path(), &key, Default::default(), false)?;
    let mut tab = tab(repo);
    let mut view = DiffView::new(key);
    view.data = Some(Ok(data));
    tab.diff = Some(view);
    Ok(tab)
}

/// Side by side, an unchanged line on the left is the old commit's, under the old name.
#[test]
fn each_half_of_a_split_diff_is_its_own_side_of_a_rename() -> Outcome {
    let repo = TestRepo::new("symbol split")?;
    let (before, after) = renamed(&repo)?;
    let mut harness = harness(shown(&repo, &after, "new.rs")?);
    let settings = crate::settings::Settings {
        diff_split: true,
        ..Default::default()
    };
    settings.put_for_test(&harness.ctx);
    harness.run_steps(4);
    let (old, new) = ((before, "old.rs"), (after, "new.rs"));
    for (half, own, other) in [(0, &old, &new), (1, &new, &old)] {
        let ask = follow(&mut harness, KEPT, 19, half)?;
        assert_eq!((ask.old, ask.at), (half == 0, Some((1, 0))));
        assert_eq!((&ask.rev, ask.path.as_deref()), (&own.0, Some(own.1)));
        assert_eq!(ask.other, Some((other.0.clone(), other.1.to_owned())));
        harness.get_by_label("Close").click();
        harness.run_steps(3);
    }
    Ok(())
}

#[test]
fn a_name_is_followed_from_a_file_and_from_its_blame() -> Outcome {
    let repo = TestRepo::new("symbol file")?;
    let (before, _) = renamed(&repo)?;
    let rev = Some(before.as_str());
    for (tab_of, read) in [(FileTab::File, true), (FileTab::Blame, false)] {
        let mut tab = tab(&repo);
        let mut view = FileView::new("old.rs", Some(before.clone()), tab_of);
        if read {
            view.text = Some(crate::repo::file_text::load(
                repo.path(),
                rev,
                "old.rs",
                false,
            ));
        } else {
            view.blame = Some(load_blame(repo.path(), rev, "old.rs", false));
        }
        tab.file_view = Some(view);
        let mut harness = harness(tab);
        harness.run_steps(4);
        let ask = follow(&mut harness, KEPT, 23, 0)?;
        assert_eq!((ask.old, ask.at), (false, Some((1, 0))));
        assert_eq!((ask.rev, ask.other), (before.clone(), None));
        let read = answer(&harness)?;
        assert_eq!((read.definitions[0].line, read.references.len()), (3, 1));
    }
    Ok(())
}

/// A menu opened on a line's +/− marker, over the one of a name, is not about that name.
#[test]
fn a_menu_on_a_marker_is_about_no_name() -> Outcome {
    let repo = TestRepo::new("symbol marker")?;
    let (_, after) = change(&repo)?;
    let mut harness = harness(shown(&repo, &after, "sums.rs")?);
    harness.run_steps(4);
    let (old, new) = (
        "pub fn total(a: u32) -> u32 {",
        "pub fn total(a: u32, b: u32) -> u32 {",
    );
    let name = position(&harness, old, 8, 0).ok_or("the line isn't painted")?;
    let start = position(&harness, new, 0, 0).ok_or("the line isn't painted")?;
    right_click(&mut harness, name);
    harness.get_by_label("Go to definition of “total”");
    right_click(&mut harness, start - egui::vec2(12.0, 0.0));
    assert!(
        harness
            .query_by_label("Go to definition of “total”")
            .is_none()
    );
    Ok(())
}

#[test]
fn what_was_left_out_is_on_the_page() -> Outcome {
    let repo = TestRepo::new("symbol limits")?;
    for (path, text) in [
        ("sums.rs", "fn other() {}\n".to_owned()),
        ("broken.rs", "fn main() { total( }\n".to_owned()),
        ("big.rs", format!("// total {}\n", "x".repeat(1 << 20))),
        ("a.java", "class A { void total() {} }\n".to_owned()),
        ("b.py", "def total(): pass\n".to_owned()),
    ] {
        std::fs::write(repo.path().join(path), text)?;
    }
    repo.git(&["add", "-A"])?;
    repo.git(&["commit", "-q", "-m", "all"])?;
    let mut harness = harness(tab(&repo));
    let ctx = harness.ctx.clone();
    let mut ask = asked("HEAD", "HEAD^");
    ask.at = None;
    ask.other = None;
    let find = SymbolAct::Find(ask, Tab::Definitions);
    harness.state_mut().tab.symbol_act(find, &ctx);
    settle(&mut harness)?;
    harness.get_by_label_contains("Inferred: names are matched by the syntax");
    harness
        .get_by_label("No definition found, but not every file with the name could be analysed.");
    harness
        .get_by_label_contains("4 files not fully analysed")
        .click();
    // The header opens over a few frames.
    harness.run_steps(20);
    for (path, why) in [
        ("broken.rs", "syntax errors: something may be missed"),
        ("big.rs", "over 1 MiB: not read"),
        ("a.java", "another language, text on 1 line: not analysed"),
    ] {
        harness.get_by_label(path);
        assert!(harness.query_all_by_label(why).next().is_some(), "{why}");
    }
    // The name typed may be of another language than the file it began in.
    harness.get_by_label("Search every language").click();
    harness.run_steps(1);
    settle(&mut harness)?;
    assert_eq!(answer(&harness)?.definitions[0].path, "b.py");
    Ok(())
}

/// The page keeps the version it pinned, for the next name typed.
#[test]
fn a_name_followed_again_keeps_its_commit_and_its_diff() -> Outcome {
    let repo = TestRepo::new("symbol pinned")?;
    let (before, after) = change(&repo)?;
    let mut harness = harness(tab(&repo));
    let ctx = harness.ctx.clone();
    for _ in 0..2 {
        let ask = asked(&format!("{after}^"), &after);
        let find = SymbolAct::Find(ask, Tab::Definitions);
        harness.state_mut().tab.symbol_act(find, &ctx);
        settle(&mut harness)?;
    }
    let page = &harness.state().tab.symbols.navigation;
    assert_eq!((&page.rev, page.searches), (&before, 1));
    harness.get_by_label("Find").click();
    harness.run_steps(1);
    settle(&mut harness)?;
    let page = &harness.state().tab.symbols.navigation;
    let ask = page.ask.clone().ok_or("nothing asked")?;
    assert_eq!(ask.path.as_deref(), Some("sums.rs"));
    assert_eq!(ask.other, Some((after, "sums.rs".into())));
    Ok(())
}

/// Escape is the page's while it is over a diff whose find bar is open, and an editor that is
/// open keeps the page away.
#[test]
fn keys_are_the_page_s_and_an_open_editor_comes_first() -> Outcome {
    let repo = TestRepo::new("symbol keys")?;
    let (_, after) = change(&repo)?;
    let ctx = egui::Context::default();
    let mut tab = shown(&repo, &after, "sums.rs")?;
    tab.find.show();
    tab.symbol_act(SymbolAct::Open, &ctx);
    assert!(tab.symbol_page_shown());
    assert!(closes(&mut tab, &ctx) && tab.find.open);
    tab.symbol_act(SymbolAct::Close, &ctx);
    assert!(!closes(&mut tab, &ctx) && !tab.find.open);

    // An editor over the page, and one the page isn't opened behind.
    for open in [true, false] {
        if open {
            tab.symbol_act(SymbolAct::Open, &ctx);
        }
        tab.rebase = Some(crate::repo::rebase::RebaseEditor::new(
            "x".into(),
            "x".into(),
            vec![],
        ));
        assert!(!tab.symbol_page_shown() && !closes(&mut tab, &ctx));
        tab.symbol_act(SymbolAct::Close, &ctx);
        tab.symbol_act(SymbolAct::Open, &ctx);
        assert!(!tab.symbols.open);
        assert!(tab.take_status().is_some(), "it says why");
        tab.rebase = None;
    }
    Ok(())
}

/// Esc takes an open menu away, not also the page or diff it was opened on.
#[test]
fn escape_over_an_open_menu_leaves_the_page_open() -> Outcome {
    let repo = TestRepo::new("symbol menu")?;
    let (_, after) = change(&repo)?;
    let ctx = egui::Context::default();
    let mut tab = shown(&repo, &after, "sums.rs")?;
    tab.symbol_act(SymbolAct::Open, &ctx);
    egui::Popup::open_id(&ctx, egui::Id::new("a menu"));
    assert!(!closes(&mut tab, &ctx));
    egui::Popup::close_all(&ctx);
    assert!(closes(&mut tab, &ctx));
    Ok(())
}

/// A definition or reference opened is marked in its file, and closing that goes back to the
/// list it was picked from; a file opened in another way just closes.
#[test]
fn a_place_opened_is_marked_and_closing_it_comes_back() -> Outcome {
    let repo = TestRepo::new("symbol back")?;
    let (_, after) = change(&repo)?;
    let ctx = egui::Context::default();
    let mut tab = shown(&repo, &after, "sums.rs")?;
    tab.file_view = None;
    let ask = asked(&after, &format!("{after}^"));
    tab.symbol_act(SymbolAct::Find(ask, Tab::References), &ctx);
    let place = Seed {
        commit: after.clone(),
        path: "main.rs".into(),
        line: 2,
    };
    let close = || Action::FileView(crate::repo::file_view::FileViewAct::Close);
    tab.apply(Action::OpenPinnedFileLine(place.clone()), &ctx);
    tab.apply(Action::Symbols(SymbolAct::Opened), &ctx);
    assert!(!tab.symbol_page_shown());
    let view = tab.file_view.as_ref().ok_or("no file")?;
    assert_eq!(view.marked_line, Some(2));
    tab.apply(close(), &ctx);
    assert!(tab.file_view.is_none() && tab.symbol_page_shown());
    assert_eq!(tab.symbols.navigation.tab, Tab::References);

    // Left for a commit of its blame or history, which the list would cover.
    tab.apply(Action::OpenPinnedFileLine(place.clone()), &ctx);
    tab.apply(Action::Symbols(SymbolAct::Opened), &ctx);
    let leave = crate::repo::file_view::FileViewAct::Leave;
    tab.apply(Action::FileView(leave), &ctx);
    tab.apply(Action::SelectHash(after), &ctx);
    assert!(tab.file_view.is_none() && !tab.symbol_page_shown());

    tab.symbol_act(SymbolAct::Close, &ctx);
    tab.apply(Action::OpenPinnedFileLine(place), &ctx);
    tab.apply(close(), &ctx);
    assert!(!tab.symbol_page_shown());
    Ok(())
}
