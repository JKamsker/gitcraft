//! What is typed and not sent, closed and opened again.

use super::speaking::theirs;
use super::*;

/// The review of a pull request of its own, opened as the window does.
fn restored(name: &str) -> Result<CloneFreeReview, &'static str> {
    let mut hosting = fake::hosting();
    hosting.path = format!("o/{name}");
    Ok(CloneFreeReview::open(
        Source::new(hosting, 7).ok_or("github.com")?,
    ))
}

/// Writes what is typed in `review` to disk, and returns what is there then.
fn written(review: &CloneFreeReview) -> crate::drafts::RepoDrafts {
    let (key, drafts) = review.drafts();
    crate::drafts::save(&key, drafts);
    crate::drafts::flush(std::time::Duration::from_secs(10));
    crate::drafts::from_disk(&key)
}

/// Types something on `line`, of the commits the fake has.
fn type_on(review: &mut CloneFreeReview, line: &LineTarget) {
    review.version = Some(Version {
        base_branch: "main".into(),
        base: BASE.into(),
        head: HEAD.into(),
    });
    review.draft.review = "So far so good".into();
    review.draft.line_text = "Why?".into();
    review.draft.target = Some(line.clone());
}

/// Loads what the fake has as the pull request restored.
fn load(review: &mut CloneFreeReview) -> Result<(), &'static str> {
    review.source = fake::source().ok_or("github.com")?;
    let ctx = egui::Context::default();
    review.ask(super::super::work::Ask::Overview, &ctx);
    run_held();
    review.update(&ctx);
    Ok(())
}

fn first_line(side: DiffSide) -> LineTarget {
    LineTarget {
        path: "src/lib.rs".into(),
        line: 1,
        side,
    }
}

#[test]
fn what_is_typed_is_there_the_next_time() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let line = first_line(DiffSide::Right);
    let mut review = restored("kept")?;
    assert!(!review.draft.has_text());
    type_on(&mut review, &line);
    assert!(review.kept_as.to_string_lossy().ends_with("/o/kept/pull/7"));
    let kept = written(&review);
    assert!(!kept.is_empty());

    let mut again = restored("kept")?;
    assert_eq!(again.draft.review, "So far so good");
    assert_eq!(again.draft.target, Some(line));
    // Not loaded yet, it is kept as it was.
    assert_eq!(again.drafts().1, kept);
    // The commits it was picked in are still the last ones.
    load(&mut again)?;
    assert!(again.draft.target.is_some() && again.draft.line_head.is_none());

    again.draft = PrDraft::default();
    assert!(written(&again).is_empty());
    Ok(())
}

#[test]
fn a_line_of_last_time_is_let_go_of_if_it_may_be_another() -> Done {
    let gh = FakeGh::with_pull_request()?;
    theirs(&gh)?;
    let typed = |name: &str, side| -> Result<_, &'static str> {
        let mut review = restored(name)?;
        type_on(&mut review, &first_line(side));
        written(&review);
        restored(name)
    };
    // What was there before depends on the branch it is proposed to, which may have changed.
    let mut old_side = typed("old-side", DiffSide::Left)?;
    assert!(old_side.draft.target.is_some());
    load(&mut old_side)?;
    assert_eq!(old_side.draft.target, None);
    assert_eq!(old_side.draft.line_text, "Why?");

    let mut pushed = typed("pushed", DiffSide::Right)?;
    let mut overview = fake::overview();
    overview["head"]["sha"] = json!("d".repeat(40));
    gh.answers("repos/o/r/pulls/7", &overview)?;
    load(&mut pushed)?;
    assert_eq!(pushed.draft.target, None);
    assert_eq!(pushed.draft.line_text, "Why?");
    Ok(())
}
