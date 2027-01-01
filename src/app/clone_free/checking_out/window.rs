//! The window of a test, and how it is waited for and used.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT as _, Queryable};

use super::super::super::{App, Tab};
use super::forge::Proposed;

pub(super) type Window<'a> = Harness<'a, App>;

pub(super) fn window<'a>() -> Window<'a> {
    let mut window = Harness::builder()
        .with_size([1400.0, 1000.0])
        .build_eframe(|cc| App::new(cc, None));
    // A busy machine may take long between a button's press and its release.
    window
        .ctx
        .options_mut(|o| o.input_options.max_click_duration = f64::INFINITY);
    window.step();
    window
}

/// Steps the window until `done`, or fails saying what it waited for and what it shows.
pub(super) fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(window) {
        assert!(Instant::now() < end, "no {what}: {:#?}", shown(window));
        // What the review without a clone asks the forge waits for this in tests.
        crate::repo::pr_view::clone_free::run_held();
        window.step();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Every text the window shows.
fn shown(window: &Window) -> Vec<String> {
    window
        .query_all(By::new())
        .filter_map(|node| {
            let node = node.accesskit_node();
            node.label().or_else(|| node.value())
        })
        .collect()
}

pub(super) fn shows(window: &Window, text: &str) -> bool {
    shown(window).iter().any(|shown| shown.contains(text))
}

/// Waits for what is called `label` and presses it, with the secondary button for its menu.
pub(super) fn press(window: &mut Window, label: &str, menu: bool) {
    until(window, label, |w| {
        w.query_by_label(label)
            .is_some_and(|node| !node.accesskit_node().is_disabled())
    });
    // What just opened is where it stays from its second frame on.
    for _ in 0..4 {
        window.step();
    }
    let node = window.get_by_label(label);
    if menu {
        node.click_secondary();
    } else {
        // Not where it is: what arrives from the forge meanwhile may move it.
        node.click_accesskit();
    }
    window.step();
    window.step();
}

pub(super) fn click(window: &mut Window, label: &str) {
    press(window, label, false);
}

/// Opens `pr` of the repository called `name` without a clone, then asks for it on this machine.
pub(super) fn check_out(window: &mut Window, name: &str, pr: &Proposed) {
    let ctx = window.ctx.clone();
    let link = format!("https://github.com/{name}/pull/{}", pr.number);
    let link = crate::launch::link::parse_web_url(&link);
    assert!(link.is_ok(), "{link:?}");
    if let Ok(link) = link {
        window.state_mut().review_link(link, &ctx);
    }
    let (title, number) = (pr.title(), format!("#{}", pr.number));
    until(window, "review", |w| shows(w, &title) && shows(w, &number));
    click(window, "Check out locally…");
}

/// Waits for the page of `pr` in a clone, with the file it adds.
pub(super) fn page(window: &mut Window, pr: &Proposed) {
    let file = format!("{}, added", pr.file());
    until(window, "page of it in a clone", |w| {
        repository(w).is_some() && shows(w, "Back to the graph") && shows(w, &file)
    });
}

/// Has `pr` of `o/r` cloned and waits for its page.
pub(super) fn cloned(window: &mut Window, pr: &Proposed) {
    check_out(window, "o/r", pr);
    click(window, "Clone");
    page(window, pr);
}

/// The folder of the repository in front.
pub(super) fn repository(window: &Window) -> Option<PathBuf> {
    let app = window.state();
    match app.tabs.get(app.active) {
        Some(Tab::Repo(repo)) => Some(repo.path.clone()),
        _ => None,
    }
}
