//! What happens when the pull request, its repository or the account changes while it is open.

use super::super::work::Ask;
use super::*;

/// Pull request 7 with `head` as its last commit, in every answer.
fn pushed(gh: &FakeGh, head: &str) -> std::io::Result<()> {
    let mut overview = fake::overview();
    overview["head"]["sha"] = json!(head);
    gh.answers("repos/o/r/pulls/7", &overview)?;
    pushed_since(gh, head)
}

/// As [`pushed`], but after the first answer.
fn pushed_since(gh: &FakeGh, head: &str) -> std::io::Result<()> {
    let mut view = fake::view();
    view["headRefOid"] = json!(head);
    let mut threads = fake::threads();
    threads["data"]["repository"]["pullRequest"]["headRefOid"] = json!(head);
    gh.says("pr_view", &view.to_string())?;
    gh.says("graphql", &threads.to_string())?;
    gh.answers(FILES, &json!([fake::changed(head)]))
}

/// Clicks the first "Load again", of an error's or the page's own.
fn load_again(page: &mut Page) -> Result<(), &'static str> {
    page.query_all_by_label("Load again")
        .next()
        .ok_or("no button")?
        .click();
    page.step();
    Ok(())
}

#[test]
fn a_push_meanwhile_is_not_mixed_in() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = opened()?;
    run_held();
    // The first answer is here; before the next ones, there is another commit.
    let head = "d".repeat(40);
    pushed_since(&gh, &head)?;
    settle(&mut page);
    let review = &page.state().review;
    assert_eq!(review.files_error, Some(ReadError::Moved));
    assert_eq!(review.talk_error, Some(ReadError::Moved));
    assert!(!review.talk);

    pushed(&gh, &head)?;
    load_again(&mut page)?;
    settle(&mut page);
    let review = &page.state().review;
    assert_eq!(review.files.to, head);
    assert_eq!(review.files.files.len(), 1);
    assert!(review.talk && review.talk_error.is_none());
    Ok(())
}

#[test]
fn loading_again_keeps_what_is_there_until_then() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    let mut overview = fake::overview();
    overview["title"] = json!("Add three");
    gh.answers("repos/o/r/pulls/7", &overview)?;
    gh.fails("pr_view", "connection reset")?;
    page.get_by_label("Load again").click();
    page.step();
    assert!(shows(&page, "Nice idea"));
    settle(&mut page);
    assert!(shows(&page, "Add three") && shows(&page, "Loading it failed: connection reset"));
    // What was said on it is still there under that.
    assert!(shows(&page, "Nice idea"));
    // The same commits: the files weren't read again.
    assert_eq!(gh.asked("/files?"), 1);
    Ok(())
}

#[test]
fn another_account_starts_over() -> Done {
    let _gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    let review = &mut page.state_mut().review;
    review.source.outdate();
    assert!(!review.source.valid());
    page.step();
    let review = &page.state().review;
    assert!(review.source.valid() && review.details.is_none());
    assert!(review.waits(|ask| *ask == Ask::Overview));
    settle(&mut page);
    assert!(shows(&page, "Add two"));
    Ok(())
}

#[test]
fn what_was_asked_for_before_a_push_is_not_taken_for_it() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = read()?;
    let head = "d".repeat(40);
    pushed(&gh, &head)?;
    gh.file(&head, "src/lib.rs", "fn three() {}\n")?;
    load_again(&mut page)?;
    // Asked for while the answer with the new commit is on its way, of the one before.
    page.state_mut().review.open_file("src/lib.rs", None);
    page.state_mut().review.pane = Pane::Whole(DiffSide::Right);
    page.step();
    let review = &page.state().review;
    assert!(review.waits(|ask| matches!(ask, Ask::Content(..))));
    assert!(review.waits(|ask| *ask == Ask::Overview));
    settle(&mut page);
    assert_eq!(page.state().review.files.to, head);
    assert!(shows(&page, "fn three() {}") && !shows(&page, "fn two() {}"));
    Ok(())
}

#[test]
fn another_base_brings_other_files() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut page = opened()?;
    run_held();
    // Between the first answer and the next ones it is proposed to another branch.
    let base = "e".repeat(40);
    let mut view = fake::view();
    view["baseRefName"] = json!("next");
    view["baseRefOid"] = json!(base);
    gh.says("pr_view", &view.to_string())?;
    settle(&mut page);
    assert_eq!(page.state().review.talk_error, Some(ReadError::Moved));

    let mut overview = fake::overview();
    overview["base"]["ref"] = json!("next");
    overview["base"]["sha"] = json!(base);
    gh.answers("repos/o/r/pulls/7", &overview)?;
    gh.answers(FILES, &json!([fake::added(HEAD)]))?;
    load_again(&mut page)?;
    settle(&mut page);
    // The same last commit, and still the files were read again.
    let review = &page.state().review;
    assert_eq!((review.files.files.len(), gh.asked("/files?")), (1, 2));
    assert!(review.talk && review.talk_error.is_none());
    assert!(shows(&page, "logo.png") && !shows(&page, "lib.rs, modified"));
    Ok(())
}

#[test]
fn a_renamed_repository_is_known_by_both_names() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut overview = fake::overview();
    overview["base"]["repo"]["full_name"] = json!("o/new");
    gh.answers("repos/o/r/pulls/7", &overview)?;
    let mut page = opened()?;
    let id = page.state().review.id();
    run_held();
    page.step();
    let review = &page.state().review;
    assert_eq!((review.name(), review.id()), ("new #7".into(), id));
    assert!(review.is_of("github.com", "o/new", 7) && review.is_of("github.com", "O/R", 7));
    assert!(!review.is_of("github.com", "o/other", 7));
    let Intent::CheckOut { urls, https, .. } = review.check_out() else {
        return Err("not to check out".into());
    };
    assert_eq!(https, "https://github.com/o/new.git");
    assert_eq!(
        urls,
        [
            "https://github.com/o/new/pull/7",
            "https://github.com/o/r/pull/7"
        ]
    );
    // Another one of it, opened by the new name before that was known, is a tab of its own.
    let other = CloneFreeReview::new(fake::source().ok_or("no source")?);
    assert_ne!(other.id(), id);
    Ok(())
}

#[test]
fn a_later_page_of_files_against_another_base_is_not_added() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let link = "Link: <https://api.github.com/x>; rel=\"next\"";
    let body = json!([fake::changed(HEAD)]).to_string();
    gh.replies(FILES, "200 OK", &[link], &body)?;
    gh.answers(
        "repos/o/r/pulls/7/files?per_page=50&page=2",
        &json!([fake::added(HEAD)]),
    )?;
    let mut page = read()?;
    let mut overview = fake::overview();
    overview["base"]["ref"] = json!("next");
    gh.answers("repos/o/r/pulls/7", &overview)?;
    click(&mut page, "Show more files (1 left)");
    let review = &page.state().review;
    assert_eq!(review.files_error, Some(ReadError::Moved));
    assert_eq!(review.files.files.len(), 1);
    Ok(())
}
