//! What a tab typed comes back in a tab opened again on the same repository, through the paths
//! the window takes, on real repositories; and goes once it is used.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::RepoTab;
use super::pr_review::{LineTarget, Posted, PrDraft};
use super::rebase::{self, Step};
use crate::drafts::{self, RepoDrafts};
use crate::git;
use crate::pull_request::DiffSide;
use crate::repo::rewrite::RewriteAct;

fn restored_tab(path: PathBuf, ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred(path, ctx);
    tab.restore_drafts();
    tab
}

/// A repository with three commits, in a fresh folder with a space and accents in its name.
fn repo(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("gitcraft drafts ünï {name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["commit", "-q", "--allow-empty", "-m", "root"],
        &["commit", "-q", "--allow-empty", "-m", "two"],
        &["commit", "-q", "--allow-empty", "-m", "three"],
    ] {
        assert!(git::run(Some(&dir), args).is_ok());
    }
    dir
}

/// Saves what `tab` has, as the window does, and waits for it to be on disk.
fn save(tab: &RepoTab) {
    for (path, drafts) in tab.all_drafts() {
        drafts::save(&path, drafts);
    }
    drafts::flush(Duration::from_secs(10));
}

/// Polls `tab` until `done`, for up to half a minute. Whether it got there.
fn settle(tab: &mut RepoTab, ctx: &egui::Context, done: impl Fn(&RepoTab) -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        tab.poll(ctx);
        if done(tab) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The drafts the next start would find for `dir`: its file's.
fn on_disk(dir: &Path) -> RepoDrafts {
    drafts::from_disk(dir)
}

#[test]
fn the_commit_message_comes_back_and_goes_once_committed() {
    let dir = repo("commit");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor
        .type_summary("Fix ünïcode in paths with spaces 🦀");
    tab.commit_editor
        .type_description("First line\n\n  indented\ttab");
    save(&tab);

    let mut again = restored_tab(dir.clone(), &ctx);
    assert_eq!(again.commit_editor.summary(), tab.commit_editor.summary());
    assert_eq!(
        again.commit_editor.description(),
        tab.commit_editor.description()
    );
    assert!(!again.commit_editor.amending());

    // Committed through the commit box's path: the message is used up.
    let _ = std::fs::write(dir.join("new file.txt"), "x\n");
    again.commit(&ctx);
    let committed = settle(&mut again, &ctx, |t| {
        t.busy_op.is_none() && t.commit_editor.summary().is_empty()
    });
    let subject = git::head_message(&dir).unwrap_or_default();
    save(&again);
    let left = on_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(committed);
    assert!(subject.starts_with("Fix ünïcode"), "{subject}");
    assert_eq!(left, RepoDrafts::default());
}

#[test]
fn a_commit_that_fails_keeps_its_message() {
    let dir = repo("commit-fails");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor.type_summary("Nothing to commit");
    // Nothing changed: git refuses the commit.
    tab.commit(&ctx);
    let done = settle(&mut tab, &ctx, |t| t.busy_op.is_none());
    save(&tab);
    let left = on_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(done);
    assert_eq!(left.commit.summary, "Nothing to commit");
}

#[test]
fn an_interactive_rebase_list_comes_back_and_goes_once_started() {
    let dir = repo("rebase");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    let commits = git::rebase_commits(&dir, "HEAD~2").unwrap_or_default();
    let mut editor = rebase::RebaseEditor::new("HEAD~2".to_owned(), "HEAD~2".to_owned(), commits);
    // Reordered, the older one reworded: what was set up is what comes back.
    editor.entries.swap(0, 1);
    editor.entries[1].step = Step::Reword;
    editor.entries[1].message = "two, reworded ✓".to_owned();
    tab.rebase = Some(editor.clone());
    save(&tab);

    let mut again = restored_tab(dir.clone(), &ctx);
    let restored = again.rebase.clone();
    let same = restored.as_ref().is_some_and(|r| {
        r.onto == editor.onto
            && r.head == editor.head
            && r.entries.len() == 2
            && r.entries
                .iter()
                .zip(&editor.entries)
                .all(|(a, b)| a.commit == b.commit && a.step == b.step && a.message == b.message)
    });

    // Started through the editor's Start: the list is used up.
    again.refs.head = git::head(&dir);
    if let Some(r) = again.rebase.as_mut() {
        r.entries.swap(0, 1);
        r.entries[0].step = Step::Pick;
    }
    again.run_rebase(&ctx);
    let started = settle(&mut again, &ctx, |t| {
        t.rebase.is_none() && t.busy_op.is_none()
    });
    save(&again);
    let left = on_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(same, "{:?}", restored.map(|r| r.entries.len()));
    assert!(started);
    assert!(left.rebase.is_none());
}

#[test]
fn a_rebase_list_cancelled_is_not_kept() {
    let dir = repo("rebase-cancel");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    let commits = git::rebase_commits(&dir, "HEAD~1").unwrap_or_default();
    tab.rebase = Some(rebase::RebaseEditor::new(
        "HEAD~1".to_owned(),
        "HEAD~1".to_owned(),
        commits,
    ));
    save(&tab);
    assert!(on_disk(&dir).rebase.is_some());
    tab.apply(super::Action::Rewrite(RewriteAct::CloseRebase), &ctx);
    save(&tab);
    let left = on_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(left, RepoDrafts::default());
}

#[test]
fn unsent_pull_request_text_comes_back_and_goes_once_sent() {
    let dir = repo("pr");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.pr_drafts.insert(
        5,
        PrDraft {
            comment: "Thanks!\nOne question".to_owned(),
            review: "Looks good".to_owned(),
            line_text: "A reply, “quoted”".to_owned(),
            ..PrDraft::default()
        },
    );
    // Nothing typed: nothing kept.
    tab.pr_drafts.insert(6, PrDraft::default());
    save(&tab);

    let mut again = restored_tab(dir.clone(), &ctx);
    let restored = again.pr_drafts.get(&5);
    let same = restored.is_some_and(|d| {
        d.comment == "Thanks!\nOne question"
            && d.review == "Looks good"
            && d.line_text == "A reply, “quoted”"
    });
    let kept_empty = again.pr_drafts.contains_key(&6);

    // The comment is sent: only it goes.
    again.pr_posted(5, Posted::Comment, Ok(()), &ctx);
    save(&again);
    let after_comment = on_disk(&dir);
    again.pr_posted(
        5,
        Posted::Review(crate::pr_post::Verdict::Comment),
        Ok(()),
        &ctx,
    );
    again.pr_posted(5, Posted::Reply { pending: false }, Ok(()), &ctx);
    save(&again);
    let after_all = on_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(same);
    assert!(!kept_empty);
    let text = after_comment
        .pull_requests
        .get(&5)
        .cloned()
        .unwrap_or_default();
    assert_eq!(text.comment, "");
    assert_eq!(text.review, "Looks good");
    assert_eq!(after_all, RepoDrafts::default());
}

#[test]
fn a_line_comment_keeps_its_line_only_while_the_pull_request_has_not_moved() {
    let dir = repo("pr-line");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    let target = LineTarget {
        path: "src/main.rs".to_owned(),
        line: 40,
        side: DiffSide::Left,
    };
    tab.pr_drafts.insert(
        3,
        PrDraft {
            target: Some(target.clone()),
            line_text: "Off by one".to_owned(),
            ..PrDraft::default()
        },
    );
    // The page isn't open, so which commits the line was picked in isn't known: the text is
    // kept, not the line.
    let without_page = tab.drafts();
    let text = without_page
        .pull_requests
        .get(&3)
        .cloned()
        .unwrap_or_default();
    assert_eq!(text.line_text, "Off by one");
    assert!(text.line.is_none());

    // Put back with the line and the commit it was picked at.
    let mut drafts = RepoDrafts::default();
    drafts.pull_requests.insert(
        3,
        crate::drafts::PrText {
            line_text: "Off by one".to_owned(),
            line: Some(crate::drafts::LineDraft {
                path: "src/main.rs".to_owned(),
                line: 40,
                new_side: false,
                head: "abc".to_owned(),
            }),
            ..Default::default()
        },
    );
    let mut again = restored_tab(dir.clone(), &ctx);
    again.put_back(drafts);
    let _ = std::fs::remove_dir_all(&dir);
    let back = again.pr_drafts.get(&3);
    assert!(back.is_some_and(|d| d.target == Some(target.clone())));
    assert!(back.is_some_and(|d| d.line_head.as_deref() == Some("abc")));
}

#[test]
fn amend_is_not_ticked_again() {
    // The last commit may be another one by the next start: a click would rewrite it.
    let dir = repo("amend");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor.type_summary("three");
    tab.commit_editor.tick_amend();
    save(&tab);
    let again = restored_tab(dir.clone(), &ctx);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(again.commit_editor.summary(), "three");
    assert!(!again.commit_editor.amending());
}

#[test]
fn sending_one_box_while_another_has_text_is_saved_at_once() {
    let dir = repo("pr-shape");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.pr_drafts.insert(
        9,
        PrDraft {
            comment: "Sent soon".to_owned(),
            review: "Still being written".to_owned(),
            ..PrDraft::default()
        },
    );
    let before = tab.draft_shapes();
    tab.pr_posted(9, Posted::Comment, Ok(()), &ctx);
    let after = tab.draft_shapes();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(after[0].1.lost_since(before[0].1));
}

#[test]
fn a_restored_line_keeps_its_head_until_the_page_is_seen() {
    let dir = repo("pr-line-kept");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    let mut drafts = RepoDrafts::default();
    let text = crate::drafts::PrText {
        line_text: "Here".to_owned(),
        line: Some(crate::drafts::LineDraft {
            path: "a.rs".to_owned(),
            line: 3,
            new_side: true,
            head: "abc".to_owned(),
        }),
        ..Default::default()
    };
    drafts.pull_requests.insert(4, text.clone());
    tab.put_back(drafts);
    // Saved again before the page was opened: the line is still there.
    let saved = tab.drafts();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(saved.pull_requests.get(&4), Some(&text));
}

#[test]
fn a_rebase_step_this_version_does_not_know_is_not_guessed() {
    let dir = repo("rebase-unknown");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    let step = crate::drafts::RebaseStep {
        hash: "a".to_owned(),
        author: String::new(),
        email: String::new(),
        summary: String::new(),
        original: String::new(),
        merge: false,
        step: "future-step".to_owned(),
        message: String::new(),
    };
    tab.put_back(RepoDrafts {
        rebase: Some(crate::drafts::RebaseDraft {
            onto: "main".to_owned(),
            onto_label: "main".to_owned(),
            head: String::new(),
            entries: vec![step],
        }),
        ..RepoDrafts::default()
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert!(tab.rebase.is_none());
    assert!(
        tab.status
            .as_deref()
            .is_some_and(|(s, error)| *error && s.contains("another version"))
    );
}

#[test]
fn two_repositories_keep_their_own_drafts() {
    let (a, b) = (repo("apart-a"), repo("apart-b"));
    let ctx = egui::Context::default();
    let mut tab_a = restored_tab(a.clone(), &ctx);
    let mut tab_b = restored_tab(b.clone(), &ctx);
    tab_a.commit_editor.type_summary("Only in a");
    tab_b.commit_editor.type_summary("Only in b");
    save(&tab_a);
    save(&tab_b);
    let (again_a, again_b) = (restored_tab(a.clone(), &ctx), restored_tab(b.clone(), &ctx));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
    assert_eq!(again_a.commit_editor.summary(), "Only in a");
    assert_eq!(again_b.commit_editor.summary(), "Only in b");
}

#[test]
fn an_empty_message_and_ticking_amend_alone_keep_nothing() {
    let dir = repo("empty");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor.type_summary("   ");
    tab.commit_editor.tick_amend();
    let drafts = tab.drafts();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(drafts.is_empty());
}

#[test]
fn sign_ins_typed_in_the_tab_are_never_kept() {
    let dir = repo("secrets");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.set_credentials(git::Credentials {
        scope: None,
        username: "me".to_owned(),
        password: "hunter2-token".to_owned(),
    });
    tab.commit_editor.type_summary("Visible");
    let json = serde_json::to_string(&tab.drafts()).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(json.contains("Visible"));
    assert!(!json.contains("hunter2"));
}

#[test]
fn a_huge_message_is_kept_in_part() {
    let dir = repo("huge");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor.type_summary("Big");
    tab.commit_editor.type_description(&"ü".repeat(1024 * 1024));
    save(&tab);
    let file = drafts::from_disk(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(file.commit.summary, "Big");
    assert!(file.commit.body.len() < tab.commit_editor.description().len());
    assert!(file.commit.body.len() >= 128 * 1024);
    assert!(file.commit.body.chars().all(|c| c == 'ü'));
}

#[test]
fn an_unopened_lazy_tab_does_not_erase_saved_drafts() {
    let dir = repo("lazy-keeps-drafts");
    let ctx = egui::Context::default();
    let mut tab = restored_tab(dir.clone(), &ctx);
    tab.commit_editor
        .type_summary("Keep this until the tab is shown");
    save(&tab);
    let mut deferred = RepoTab::new_deferred(dir.clone(), &ctx);
    assert!(deferred.all_drafts().is_empty());
    assert!(deferred.draft_shapes().is_empty());
    save(&deferred);
    deferred.restore_drafts();
    assert_eq!(
        deferred.commit_editor.summary(),
        tab.commit_editor.summary()
    );
    let _ = std::fs::remove_dir_all(dir);
}
