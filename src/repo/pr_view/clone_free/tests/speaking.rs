//! Saying something on the pull request: what is sent, and what becomes of what was typed.

use serde_json::Value;

use super::*;

const COMMENTS: &str = "sent_repos_o_r_issues_7_comments";
const REVIEWS: &str = "sent_repos_o_r_pulls_7_reviews";

/// The pull request as somebody else's, seen by an account that may answer its thread.
pub(super) fn theirs(gh: &FakeGh) -> std::io::Result<Value> {
    let mut threads = fake::threads();
    threads["data"]["viewer"] = json!({"login": "bob"});
    let thread = &mut threads["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"][0];
    thread["viewerCanReply"] = json!(true);
    thread["viewerCanResolve"] = json!(true);
    gh.says("graphql", &threads.to_string())?;
    Ok(threads)
}

/// Has `threads` say that a review was started, with a comment on the first line.
fn with_pending(mut threads: Value) -> Value {
    let pull_request = &mut threads["data"]["repository"]["pullRequest"];
    pull_request["pending"] = json!({"nodes": [{"id": "R1"}]});
    let mut thread = pull_request["reviewThreads"]["nodes"][0].clone();
    thread["id"] = json!("T2");
    thread["line"] = json!(1);
    thread["comments"]["nodes"][0]["id"] = json!("C2");
    thread["comments"]["nodes"][0]["body"] = json!("Rename it");
    thread["comments"]["nodes"][0]["state"] = json!("PENDING");
    if let Some(nodes) = pull_request["reviewThreads"]["nodes"].as_array_mut() {
        nodes.push(thread);
    }
    threads
}

fn press(page: &mut Page, label: &str) {
    page.get_by_label(label).click();
    page.step();
}

/// The `Comment` button of the page (`true`) or of the review, which is further right.
fn comment_button(page: &mut Page, of_page: bool) -> Result<(), &'static str> {
    let mut buttons: Vec<_> = page.query_all_by_label("Comment").collect();
    buttons.sort_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    let button = if of_page {
        buttons.first()
    } else {
        buttons.last()
    };
    button.ok_or("no button")?.click();
    page.step();
    Ok(())
}

fn open_line(page: &mut Page, line: &str) {
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(page);
    click(page, &format!("Comment on this line, line {line}"));
}

#[test]
fn a_comment_is_sent_and_then_shown() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    page.state_mut().review.draft.comment = "Nice \"work\"\nreally".into();
    page.step();
    comment_button(&mut page, true)?;
    // On its way: nothing else is sent meanwhile, and what was typed is still there.
    assert!(page.state().review.draft.posting && page.state().review.unsent());
    let mut view = fake::view();
    view["comments"][0]["body"] = json!("Nice work really");
    gh.says("pr_view", &view.to_string())?;
    settle(&mut page);
    assert_eq!(
        gh.sent(),
        [(COMMENTS.into(), json!({"body": "Nice \"work\"\nreally"}))]
    );
    assert!(shows(&page, "Nice work really"));
    let review = &mut page.state_mut().review;
    assert!(!review.unsent() && !review.draft.posting);
    let said = review.poll(&egui::Context::default());
    assert_eq!(said, Some(("Comment sent".into(), false)));
    Ok(())
}

#[test]
fn a_review_goes_out_on_the_commit_shown() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    page.state_mut().review.draft.review = "Split it".into();
    page.step();
    press(&mut page, "Request changes");
    settle(&mut page);
    press(&mut page, "Approve");
    settle(&mut page);
    let review = |event: &str, body: &str| {
        let sent = json!({"commit_id": HEAD, "event": event, "body": body});
        (REVIEWS.to_owned(), sent)
    };
    assert_eq!(
        gh.sent(),
        [review("REQUEST_CHANGES", "Split it"), review("APPROVE", "")]
    );
    Ok(())
}

#[test]
fn nobody_approves_their_own() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut threads = theirs(&gh)?;
    threads["data"]["viewer"]["login"] = json!("ada");
    gh.says("graphql", &threads.to_string())?;
    let mut page = read()?;
    press(&mut page, "Approve");
    settle(&mut page);
    assert!(gh.sent().is_empty());
    Ok(())
}

#[test]
fn a_line_of_the_changes_takes_a_comment() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    open_line(&mut page, "1");
    page.state_mut().review.draft.line_text = "Why?".into();
    page.step();
    press(&mut page, "Comment now");
    settle(&mut page);
    let comment = json!({"path": "src/lib.rs", "line": 1, "side": "RIGHT", "body": "Why?"});
    assert_eq!(
        gh.sent(),
        [(
            REVIEWS.into(),
            json!({"commit_id": HEAD, "event": "COMMENT", "body": "", "comments": [comment]})
        )]
    );
    // The panel goes with what was sent.
    assert!(!shows(&page, "Comment now"));
    assert!(!page.state().review.unsent());
    Ok(())
}

#[test]
fn comments_wait_in_a_review_until_it_is_sent() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let threads = theirs(&gh)?;
    let started =
        json!({"data": {"addPullRequestReview": {"pullRequestReview": {"id": "R1"}}}}).to_string();
    gh.says("addPullRequestReview", &started)?;
    let mut page = read()?;
    open_line(&mut page, "1");
    page.state_mut().review.draft.line_text = "Rename it".into();
    page.step();
    press(&mut page, "Add to review");
    gh.says("graphql", &with_pending(threads).to_string())?;
    settle(&mut page);
    assert!(shows(&page, "Rename it"));
    comment_button(&mut page, false)?;
    settle(&mut page);
    let names: Vec<_> = gh.sent().into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        names,
        [
            "addPullRequestReview",
            "addPullRequestReviewThread",
            "submitPullRequestReview"
        ]
    );
    let sent = gh.sent();
    assert_eq!(
        sent[0].1,
        json!({"pullRequestId": "PR_1", "commitOID": HEAD})
    );
    assert_eq!(sent[1].1["pullRequestReviewId"], "R1");
    assert_eq!(sent[2].1["event"], "COMMENT");
    Ok(())
}

#[test]
fn a_thread_is_answered_and_resolved() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(&mut page);
    click(&mut page, "Line 2");
    page.state_mut().review.draft.line_text = "For three".into();
    page.step();
    press(&mut page, "Reply");
    settle(&mut page);
    press(&mut page, "Resolve");
    settle(&mut page);
    assert_eq!(
        gh.sent(),
        [
            (
                "addPullRequestReviewThreadReply".into(),
                json!({"pullRequestReviewThreadId": "T1", "body": "For three"})
            ),
            ("resolveReviewThread".into(), json!({"threadId": "T1"})),
        ]
    );
    Ok(())
}

#[test]
fn what_could_not_be_sent_stays_and_says_why() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    gh.fails(COMMENTS, "gh: Must have read access (HTTP 403)")?;
    let mut page = read()?;
    let asked = gh.asked("pr view");
    page.state_mut().review.draft.comment = "Nice".into();
    page.step();
    comment_button(&mut page, true)?;
    settle(&mut page);
    assert!(shows(&page, "Must have read access"));
    let review = &mut page.state_mut().review;
    assert_eq!(review.draft.comment, "Nice");
    assert!(!review.draft.posting);
    assert_eq!(gh.asked("pr view"), asked, "nothing changed");
    // The page may not show by then: the window says it too.
    let said = review.poll(&egui::Context::default());
    assert!(said.is_some_and(|(why, error)| error && why.contains("read access")));
    Ok(())
}

#[test]
fn what_is_pending_is_not_touched_until_it_was_read_again() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let threads = with_pending(theirs(&gh)?);
    gh.says("graphql", &threads.to_string())?;
    let mut page = read()?;
    open_line(&mut page, "2");
    assert!(shows(&page, "Remove the comment"));
    page.state_mut().review.draft.line_text = "And this".into();
    page.step();
    gh.fails("graphql", "connection reset")?;
    press(&mut page, "Reply");
    settle(&mut page);
    assert_eq!(gh.sent().len(), 1);
    // The one comment shown isn't the only one: without it the review isn't empty.
    assert!(!shows(&page, "Remove the comment") && !shows(&page, "Approve"));
    assert!(shows(&page, "couldn't be read again after what you sent"));

    gh.says("graphql", &threads.to_string())?;
    press(&mut page, "Try again");
    settle(&mut page);
    assert!(shows(&page, "Approve"));
    assert!(!shows(&page, "couldn't be read again after what you sent"));
    Ok(())
}

#[test]
fn what_arrives_while_the_tab_is_hidden_is_not_unsent() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    page.state_mut().review.draft.comment = "Nice".into();
    page.step();
    comment_button(&mut page, true)?;
    let review = &mut page.state_mut().review;
    assert!(review.is_sending() && review.poll(&egui::Context::default()).is_none());
    run_held();
    // As the window does for every tab: this one isn't drawn.
    let said = review.poll(&egui::Context::default());
    assert_eq!(said, Some(("Comment sent".into(), false)));
    assert!(!review.unsent() && review.drafts().1.is_empty());
    settle(&mut page);
    assert!(!page.state().review.draft.posting);
    Ok(())
}

#[test]
fn escape_closes_the_line() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    open_line(&mut page, "1");
    assert!(shows(&page, "Comment now"));
    page.key_press(egui::Key::Escape);
    page.step();
    page.step();
    assert!(!shows(&page, "Comment now"));
    assert_eq!(page.state().review.open.as_deref(), Some("src/lib.rs"));
    Ok(())
}

#[test]
fn another_account_keeps_a_line_of_the_same_commits() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    for pushed in [false, true] {
        let mut page = read()?;
        open_line(&mut page, "1");
        page.state_mut().review.draft.line_text = "Why?".into();
        if pushed {
            let mut overview = fake::overview();
            overview["head"]["sha"] = json!("d".repeat(40));
            gh.answers("repos/o/r/pulls/7", &overview)?;
        }
        page.state_mut().review.source.outdate();
        page.step();
        settle(&mut page);
        let draft = &page.state().review.draft;
        assert_eq!(draft.target.is_none(), pushed);
        assert_eq!(draft.line_text, "Why?");
    }
    Ok(())
}

#[test]
fn another_account_keeps_what_is_typed() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    page.state_mut().review.draft.comment = "Nice".into();
    page.state_mut().review.draft.review = "Later".into();
    page.step();
    comment_button(&mut page, true)?;
    // The settings change while it is on its way.
    page.state_mut().review.source.outdate();
    page.step();
    let review = &page.state().review;
    assert!(review.sending.is_some() && review.details.is_none());
    assert_eq!(review.draft.comment, "Nice");
    settle(&mut page);
    let draft = &page.state().review.draft;
    assert_eq!(
        (draft.comment.as_str(), draft.review.as_str()),
        ("", "Later")
    );
    assert!(!draft.posting);
    assert_eq!(gh.sent().len(), 1);
    Ok(())
}

#[test]
fn a_line_picked_is_let_go_of_once_there_are_new_commits() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let mut page = read()?;
    open_line(&mut page, "1");
    page.state_mut().review.draft.line_text = "Why?".into();
    // The same commits: it stays.
    page.get_by_label("Load again").click();
    page.step();
    settle(&mut page);
    assert!(page.state().review.draft.target.is_some());

    let mut overview = fake::overview();
    overview["head"]["sha"] = json!("d".repeat(40));
    gh.answers("repos/o/r/pulls/7", &overview)?;
    page.get_by_label("Load again").click();
    page.step();
    settle(&mut page);
    let draft = &page.state().review.draft;
    assert_eq!((&draft.target, draft.line_text.as_str()), (&None, "Why?"));
    Ok(())
}

#[test]
fn without_its_threads_no_review_is_offered() -> Done {
    let gh = FakeGh::with_pull_request()?;
    gh.fails("graphql", "connection reset")?;
    let mut page = read()?;
    // A review started elsewhere couldn't be told from none.
    assert!(!shows(&page, "Approve"));
    page.state_mut().review.open_file("src/lib.rs", None);
    settle(&mut page);
    assert!(!shows(&page, "Comment on this line"));
    Ok(())
}
