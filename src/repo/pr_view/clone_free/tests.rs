//! The review as it is used, against a `gh` that answers from files. No repository is anywhere:
//! neither `git` nor a clone is needed for any of it.
#![cfg(unix)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::*;
use crate::forge::clone_free::fake::{self, BASE, FILES, FakeGh, HEAD, MERGE_BASE};
use crate::keymap;

mod reading;
mod speaking;
mod typed;
mod versions;

type Done = Result<(), Box<dyn std::error::Error>>;

struct Tab {
    review: CloneFreeReview,
    intents: Vec<Intent>,
    styled: bool,
}

type Page<'a> = Harness<'a, Tab>;

/// The tab in a window of its own, as it is before anything was answered.
fn opened<'a>() -> Result<Page<'a>, &'static str> {
    crate::i18n::set_language("en-US");
    let source = fake::source().ok_or("github.com can be reviewed without a clone")?;
    let tab = Tab {
        review: CloneFreeReview::new(source),
        intents: Vec::new(),
        styled: false,
    };
    let mut page = Harness::builder()
        .with_size([1200.0, 1600.0])
        .build_ui_state(
            |ui, tab: &mut Tab| {
                if !tab.styled {
                    crate::theme::install_fonts(ui.ctx());
                    crate::theme::apply(ui.ctx(), &Default::default(), &Default::default());
                    egui_extras::install_image_loaders(ui.ctx());
                    tab.styled = true;
                    return;
                }
                // As the window does for the tab shown.
                keymap::active(ui.ctx(), tab.review.key_scopes());
                egui::CentralPanel::default().show(ui, |ui| {
                    tab.intents.extend(tab.review.ui(ui));
                });
            },
            tab,
        );
    page.step();
    page.step();
    Ok(page)
}

/// Runs what was asked for until nothing more is.
fn settle(page: &mut Page) {
    for _ in 0..12 {
        let ran = run_held();
        page.step();
        page.step();
        if ran == 0 && page.state().review.pending.is_empty() {
            return;
        }
    }
    assert!(page.state().review.pending.is_empty(), "it never settles");
}

fn read<'a>() -> Result<Page<'a>, &'static str> {
    let mut page = opened()?;
    settle(&mut page);
    Ok(page)
}

fn click(page: &mut Page, label: &str) {
    page.get_by_label_contains(label).click();
    page.step();
    settle(page);
}

fn shows(page: &Page, text: &str) -> bool {
    page.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn the_page_shows_all_of_the_pull_request() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let page = read()?;
    for text in [
        "Add two",
        "Shown without a clone",
        "build",
        "lint",
        "Nice idea",
        "Ship it",
        "Why two?",
        "COMMITS (1)",
        "logo.png",
    ] {
        assert!(shows(&page, text), "{text}");
    }
    // No file was read: none was looked at.
    assert_eq!(gh.asked("/contents/"), 0);
    assert!(!shows(&page, "Dismiss"));
    Ok(())
}

#[test]
fn a_file_is_read_when_it_is_looked_at() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    click(&mut page, "lib.rs, modified");
    let review = &page.state().review;
    let drawn = review.drawn.get(&"src/lib.rs".to_owned());
    assert!(matches!(drawn, Some(Ok(data)) if data.lines.len() == 3));
    assert_eq!(gh.asked("/contents/"), 0);
    assert!(shows(&page, "1 discussion on this file"));

    click(&mut page, "File after");
    assert!(shows(&page, "fn two() {}"));
    click(&mut page, "File before");
    assert!(!shows(&page, "fn two() {}") && shows(&page, "fn one() {}"));
    assert_eq!((gh.asked("/contents/"), gh.asked("/compare/")), (2, 1));
    // Both are kept.
    click(&mut page, "File after");
    assert_eq!(gh.asked("/contents/"), 2);

    click(&mut page, "Back to the pull request");
    assert!(shows(&page, "COMMITS (1)"));
    Ok(())
}

#[test]
fn a_file_without_a_patch_says_so() -> Done {
    let _gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    click(&mut page, "logo.png, added");
    assert!(shows(&page, "GitHub sends no changes for this file"));
    page.get_by_label("File before").click();
    page.step();
    settle(&mut page);
    assert!(shows(&page, "there is nothing before it"));
    // It isn't there: the fake has no such file.
    page.get_by_label("File after").click();
    page.step();
    settle(&mut page);
    assert!(shows(&page, "GitHub has no such pull request or file"));
    Ok(())
}

#[test]
fn a_comment_leads_to_its_line() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(&mut page);
    click(&mut page, "Line 2");
    let review = &page.state().review;
    assert_eq!((review.pane, &review.goto), (Pane::Changes, &None));

    // One on a line the patch leaves out is shown in the file.
    let line = LineTarget {
        path: "src/lib.rs".into(),
        line: 40,
        side: DiffSide::Right,
    };
    page.state_mut().review.open_file("src/lib.rs", Some(line));
    page.step();
    settle(&mut page);
    assert_eq!(page.state().review.pane, Pane::Whole(DiffSide::Right));
    assert_eq!(gh.asked("/contents/"), 1);
    Ok(())
}

#[test]
fn files_come_a_page_at_a_time() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let more = |page: u32| format!("repos/o/r/pulls/7/files?per_page=50&page={page}");
    let link = "Link: <https://api.github.com/x>; rel=\"next\"";
    let body = json!([fake::changed(HEAD)]).to_string();
    gh.replies(FILES, "200 OK", &[link], &body)?;
    gh.answers(&more(2), &json!([fake::added(HEAD)]))?;
    let mut page = read()?;
    assert!(!shows(&page, "logo.png"));
    assert_eq!(gh.asked("/files?"), 1);
    click(&mut page, "Show more files (1 left)");
    assert!(shows(&page, "logo.png"));
    assert!(!shows(&page, "Show more files"));

    // A file on a page not read yet is looked for.
    let mut page = read()?;
    page.state_mut().review.open_file("logo.png", None);
    settle(&mut page);
    assert!(page.state().review.opened().is_some());
    Ok(())
}

#[test]
fn a_rate_limit_is_waited_out() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let limit = |reset: u64| json!({"resources": {"graphql": {"remaining": 0, "reset": reset}}});
    gh.fails("pr_view", "GraphQL: API rate limit exceeded for user ID 1.")?;
    gh.answers(
        "rate_limit",
        &limit(u64::try_from(crate::git::now())? + 600),
    )?;
    let mut page = read()?;
    // The files, which count against another limit, are there all the same.
    assert!(shows(
        &page,
        "GitHub takes no more requests from this account until"
    ));
    assert!(shows(&page, "lib.rs, modified"));
    let asked = gh.log().lines().count();
    click(&mut page, "Try again");
    assert_eq!(gh.log().lines().count(), asked);

    // One that is over is asked again.
    gh.answers("rate_limit", &limit(1))?;
    page.state_mut().review.limits = Limits::default();
    click(&mut page, "Try again");
    gh.says("pr_view", &fake::view().to_string())?;
    click(&mut page, "Try again");
    assert!(shows(&page, "Nice idea"));
    Ok(())
}

#[test]
fn a_missing_login_leads_to_the_settings() -> Done {
    let gh = FakeGh::new()?;
    gh.fails(
        "repos/o/r/pulls/7",
        "To get started with GitHub CLI, please run:  gh auth login",
    )?;
    let mut page = read()?;
    assert!(shows(&page, "gh auth login --hostname github.com"));
    page.get_by_label("Connection settings…").click();
    page.step();
    assert_eq!(page.state().intents, [Intent::Settings]);

    // Signed in meanwhile.
    gh.answers("repos/o/r/pulls/7", &fake::overview())?;
    click(&mut page, "Try again");
    assert!(shows(&page, "Add two"));
    Ok(())
}

#[test]
fn a_file_passed_over_is_not_read() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.open_file("logo.png", None);
    page.state_mut().review.pane = Pane::Whole(DiffSide::Right);
    page.step();
    page.state_mut().review.open_file("src/lib.rs", None);
    page.step();
    settle(&mut page);
    assert_eq!(gh.asked("logo.png"), 0);
    Ok(())
}

#[test]
fn checking_out_names_where_to_clone_from() -> Done {
    let _gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.get_by_label("Check out locally…").click();
    page.step();
    assert_eq!(
        page.state().intents,
        [Intent::CheckOut {
            urls: vec!["https://github.com/o/r/pull/7".into()],
            https: "https://github.com/o/r.git".into(),
            ssh: "git@github.com:o/r.git".into(),
        }]
    );
    Ok(())
}

#[test]
fn a_renamed_file_is_read_under_its_old_name() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut renamed = fake::changed(HEAD);
    renamed["status"] = json!("renamed");
    renamed["previous_filename"] = json!("src/old.rs");
    gh.answers(FILES, &json!([renamed]))?;
    gh.file(MERGE_BASE, "src/old.rs", "fn older() {}\n")?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(&mut page);
    click(&mut page, "File before");
    assert!(shows(&page, "fn older() {}"));
    assert_eq!(gh.asked(BASE), 1);
    Ok(())
}

#[test]
fn a_whole_file_can_be_copied() -> Done {
    let _gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    page.state_mut().review.pane = Pane::Whole(DiffSide::Right);
    settle(&mut page);
    page.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    page.step();
    page.event(egui::Event::Copy);
    page.step();
    let copied = page
        .output()
        .platform_output
        .commands
        .iter()
        .any(|command| {
            matches!(command, egui::OutputCommand::CopyText(text)
            if text == "fn one() {}\nfn two() {}")
        });
    assert!(copied);
    Ok(())
}

#[test]
fn a_file_on_a_page_that_failed_says_why() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let next = "repos/o/r/pulls/7/files?per_page=50&page=2";
    let link = "Link: <https://api.github.com/x>; rel=\"next\"";
    let body = json!([fake::changed(HEAD)]).to_string();
    gh.replies(FILES, "200 OK", &[link], &body)?;
    gh.fails(next, "connection reset")?;
    let mut page = read()?;
    page.state_mut().review.open_file("logo.png", None);
    settle(&mut page);
    assert!(shows(&page, "connection reset"));
    assert!(!shows(
        &page,
        crate::i18n::text("clone-free-file-not-listed")
    ));
    gh.answers(next, &json!([fake::added(HEAD)]))?;
    // Beside the file, not under the list.
    page.query_all_by_label("Try again")
        .next()
        .ok_or("no button")?
        .click();
    page.step();
    settle(&mut page);
    assert!(page.state().review.opened().is_some());
    Ok(())
}

#[test]
fn an_account_on_another_host_is_named() -> Done {
    let _gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.error = Some(ReadError::OtherAccount {
        account: "ada".into(),
        on: "github.example".into(),
        host: "github.com".into(),
    });
    page.step();
    assert!(shows(
        &page,
        "choose the GitHub account ada on github.example"
    ));
    assert!(shows(&page, "Connection settings…"));
    Ok(())
}
