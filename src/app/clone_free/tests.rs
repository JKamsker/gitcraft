use super::*;
use crate::launch::{Resolved, Then};
use std::path::PathBuf;

fn app() -> App {
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx);
    let mut app = App::launched_using(&cc, None, || Ok("git version recorded".into()));
    app.tabs = vec![Tab::Home];
    app.active = 0;
    app
}

fn hosting() -> Hosting {
    Hosting {
        forge: crate::forge::Forge::GitHub,
        host: "github.com".into(),
        path: "o/r".into(),
        web: "https://github.com".into(),
    }
}

/// Hands the app `then` as what a request came to.
fn resolved(app: &mut App, then: Then) {
    app.recorded_launch(
        egui::ViewportId::ROOT,
        Resolved {
            root: PathBuf::new(),
            then,
        },
    );
    app.poll_launch(&egui::Context::default());
}

fn review(number: u64) -> Then {
    Then::Review {
        hosting: hosting(),
        number,
    }
}

#[test]
fn a_linked_pull_request_opens_in_one_tab() {
    let mut app = app();
    resolved(&mut app, review(7));
    // In place of the start page, which was left for it.
    assert!(matches!(app.tabs.as_slice(), [Tab::Review(r)] if r.name() == "r #7"));
    resolved(&mut app, review(8));
    assert_eq!((app.tabs.len(), app.active), (2, 1));
    resolved(&mut app, review(7));
    assert_eq!((app.tabs.len(), app.active), (2, 0));
    // It is no repository: there is none to open again on the next start.
    assert!(app.open_repos().0.is_empty() && app.recent.is_empty());
}

#[test]
fn checking_out_offers_the_clone_and_opens_the_pull_request_in_it()
-> Result<(), Box<dyn std::error::Error>> {
    let mut app = app();
    resolved(&mut app, review(7));
    let clone = || Then::CloneToReview {
        https: "https://github.com/o/r.git".into(),
        ssh: "git@github.com:o/r.git".into(),
        number: 7,
    };
    resolved(&mut app, clone());
    assert_eq!(
        app.clone_url().as_deref(),
        Some("https://github.com/o/r.git")
    );
    // Another one waits for that.
    resolved(&mut app, clone());
    assert_eq!(app.toasts.len(), 1);

    let folder = tempfile::tempdir()?;
    let root = folder.path().to_owned();
    app.finish_recorded_clone(root.clone(), &egui::Context::default());
    assert!(app.clone_form.is_none());
    assert!(app.awaits(&root, &Then::ClonedPullRequest(7)));
    Ok(())
}

/// The app with the dialog to clone pull request 7's repository open.
fn cloning() -> App {
    let mut app = app();
    resolved(
        &mut app,
        Then::CloneToReview {
            https: "https://github.com/o/r.git".into(),
            ssh: "git@github.com:o/r.git".into(),
            number: 7,
        },
    );
    app
}

#[test]
fn a_clone_that_did_not_open_shows_no_pull_request() -> Result<(), Box<dyn std::error::Error>> {
    let ctx = egui::Context::default();
    let folder = tempfile::tempdir()?;
    let root = folder.path().to_owned();
    for (cancelled, open_after) in [(true, true), (false, false)] {
        let mut app = cloning();
        app.end_recorded_clone(root.clone(), cancelled, open_after, &ctx);
        assert!(!app.awaits(&root, &Then::ClonedPullRequest(7)));
        assert!(matches!(app.tabs.as_slice(), [Tab::Home]));
        // Nor is it kept for the next clone.
        app.start_clone();
        app.finish_recorded_clone(root.clone(), &ctx);
        assert!(!app.awaits(&root, &Then::ClonedPullRequest(7)));
    }
    Ok(())
}

#[test]
fn a_clone_on_another_machine_opens_it_under_the_folder_found_there() {
    let ctx = egui::Context::default();
    let mut app = app();
    let folder = PathBuf::from("/home/ada/r");
    app.recorded_connection_completion(egui::ViewportId::ROOT, folder.clone());
    if let Some(connecting) = app.connecting.last_mut() {
        connecting.then = Some(Then::ClonedPullRequest(7));
    }
    app.poll_connecting(&ctx);
    assert!(app.awaits(&folder, &Then::ClonedPullRequest(7)));
}

#[test]
fn only_github_pull_requests_are_offered_without_a_clone() -> Result<(), String> {
    let offered = |url: &str| parse_web_url(url).map(|link| reviewable(&link));
    assert!(offered("https://github.com/o/r/pull/7")?);
    assert!(offered("https://github.example/o/r/pull/7/files")?);
    assert!(!offered("https://github.com/o/r")?);
    assert!(!offered("https://codeberg.org/o/r/pulls/7")?);
    assert!(!offered("https://gitlab.com/o/r/-/merge_requests/7")?);
    Ok(())
}

#[test]
fn text_not_sent_outlives_the_tab_and_keeps_the_profile() -> Result<(), &'static str> {
    let ctx = egui::Context::default();
    let mut app = app();
    let open = |app: &mut App| {
        let hosting = Hosting {
            path: "o/typed".into(),
            ..hosting()
        };
        resolved(app, Then::Review { hosting, number: 7 });
    };
    let typed = |app: &mut App| match app.tabs.as_mut_slice() {
        [Tab::Review(review)] => Ok(std::mem::take(review.comment_mut())),
        _ => Err("one review is open"),
    };
    open(&mut app);
    assert!(app.can_switch_profile());
    if let [Tab::Review(review)] = app.tabs.as_mut_slice() {
        *review.comment_mut() = "Nice".into();
    }
    assert!(!app.can_switch_profile());
    app.close_tab(0, &ctx);
    assert!(matches!(app.tabs.as_slice(), [Tab::Home]));
    open(&mut app);
    assert_eq!(typed(&mut app)?, "Nice");
    // Sent or deleted since: nothing comes back.
    app.close_tab(0, &ctx);
    open(&mut app);
    assert_eq!(typed(&mut app)?, "");
    Ok(())
}

#[test]
fn closing_the_tab_does_not_lose_what_became_of_a_comment() -> Result<(), Box<dyn std::error::Error>>
{
    let ctx = egui::Context::default();
    let mut app = app();
    let hosting = Hosting {
        path: "o/closed".into(),
        ..hosting()
    };
    let open = |app: &mut App| {
        let hosting = hosting.clone();
        resolved(app, Then::Review { hosting, number: 7 });
    };
    fn review(app: &mut App) -> Result<&mut CloneFreeReview, &'static str> {
        match app.tabs.as_mut_slice() {
            [Tab::Review(review)] => Ok(review),
            _ => Err("one review is open"),
        }
    }
    for refused in [false, true] {
        open(&mut app);
        *review(&mut app)?.comment_mut() = "Nice".into();
        let answer = review(&mut app)?.sending_comment();
        app.close_tab(0, &ctx);
        app.poll_reviews(&ctx);
        assert_eq!((app.closed_reviews.len(), app.toasts.len()), (1, 0));
        // Opened again meanwhile, it is the same one.
        open(&mut app);
        assert!(app.closed_reviews.is_empty() && review(&mut app)?.is_sending());
        app.close_tab(0, &ctx);

        answer.send(if refused { Err("No".into()) } else { Ok(()) })?;
        app.poll_reviews(&ctx);
        assert!(app.closed_reviews.is_empty());
        assert_eq!(app.toasts.len(), 1);
        app.toasts.clear();
        open(&mut app);
        let typed = std::mem::take(review(&mut app)?.comment_mut());
        assert_eq!(typed, if refused { "Nice" } else { "" });
        app.close_tab(0, &ctx);
    }
    Ok(())
}
