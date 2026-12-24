//! Reading with the keyboard, and keeping what was read when something changes or fails.

use super::*;

/// Presses `key` and lets the page take it in.
fn press(page: &mut Page, key: egui::Key) {
    page.key_press(key);
    for _ in 0..4 {
        page.step();
    }
}

#[test]
fn files_out_of_sight_are_reached_with_the_arrows() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let files: Vec<_> = (0..50)
        .map(|i| {
            let mut file = fake::changed(HEAD);
            file["filename"] = json!(format!("src/f{i:02}.rs"));
            file
        })
        .collect();
    gh.answers(FILES, &json!(files))?;
    let mut page = read()?;
    page.set_size(egui::vec2(900.0, 500.0));
    page.step();
    assert!(!shows(&page, "f49.rs"));
    page.get_by_label_contains("f00.rs").focus();
    page.step();
    press(&mut page, egui::Key::ArrowDown);
    press(&mut page, egui::Key::End);
    assert!(shows(&page, "f49.rs"));
    press(&mut page, egui::Key::ArrowUp);
    press(&mut page, egui::Key::Enter);
    assert_eq!(page.state().review.open.as_deref(), Some("src/f48.rs"));
    Ok(())
}

#[test]
fn a_patch_is_read_without_a_mouse() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let lines: String = (0..200).map(|i| format!("\n+line number {i}")).collect();
    let mut long = fake::changed(HEAD);
    long["patch"] = json!(format!("@@ -0,0 +1,200 @@{lines}"));
    gh.answers(FILES, &json!([long]))?;
    let mut page = read()?;
    click(&mut page, "lib.rs, modified");
    assert!(shows(&page, "line number 0") && !shows(&page, "line number 199"));
    page.get_by_role_and_label(egui::accesskit::Role::Pane, "Changes")
        .focus();
    page.step();
    press(&mut page, egui::Key::End);
    assert!(shows(&page, "line number 199"));
    press(&mut page, egui::Key::Home);
    assert!(shows(&page, "line number 0"));
    Ok(())
}

#[test]
fn another_theme_does_not_read_a_file_again() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    page.state_mut().review.pane = Pane::Whole(DiffSide::Right);
    settle(&mut page);
    let review = &mut page.state_mut().review;
    review.dark = !review.dark;
    page.step();
    // The old colours stay until the new ones are there.
    assert!(shows(&page, "fn two() {}"));
    settle(&mut page);
    assert!(shows(&page, "fn two() {}"));
    assert_eq!(gh.asked("/contents/"), 1);
    Ok(())
}

#[test]
fn loading_again_asks_for_a_file_that_failed() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let endpoint = format!("repos/o/r/contents/src/lib.rs?ref={HEAD}");
    gh.fails(&endpoint, "connection reset")?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    page.state_mut().review.pane = Pane::Whole(DiffSide::Right);
    settle(&mut page);
    assert!(shows(&page, "connection reset"));
    gh.file(HEAD, "src/lib.rs", "fn now() {}\n")?;
    let ctx = page.ctx.clone();
    // As F5 does.
    page.state_mut().review.load_again(&ctx);
    settle(&mut page);
    assert!(shows(&page, "fn now() {}"));
    Ok(())
}

#[test]
fn discussions_that_fail_to_load_do_not_vanish() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(&mut page);
    gh.fails("graphql", "connection reset")?;
    let ctx = page.ctx.clone();
    page.state_mut().review.load_again(&ctx);
    settle(&mut page);
    assert!(shows(&page, "1 discussion on this file"));
    assert!(shows(&page, "Discussions on this file may be missing"));

    // Without any from before, the rest is shown, and why they aren't.
    let mut page = read()?;
    assert!(shows(&page, "Nice idea") && !shows(&page, "Why two?"));
    assert!(shows(&page, "connection reset"));
    gh.says("graphql", &fake::threads().to_string())?;
    click(&mut page, "Try again");
    assert!(shows(&page, "Why two?"));
    Ok(())
}

#[test]
fn a_host_from_a_link_is_not_vouched_for() {
    crate::i18n::set_language("en-US");
    let told = |host: &str| say::words(&ReadError::SignIn { host: host.into() });
    assert!(!told("github.com").contains("Only if you know it"));
    assert!(told("github.com.evil.example").contains("Only if you know it"));
}
