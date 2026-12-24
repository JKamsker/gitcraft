//! The packet through the tab: its window reads the changes from a real repository, saves only
//! what it has checked, and starts over when the pull request is read again.

use std::time::{Duration, Instant};

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::read::Omitted;
use super::*;
use crate::git::stack::test_repo::TestRepo;
use crate::pr_threads::{Thread, ThreadComment};
use crate::pull_request::DiffSide;
use crate::repo::Action;
use crate::repo::hang_diagnostics;

fn settle(
    tab: &mut RepoTab,
    ctx: &egui::Context,
    done: impl Fn(&State) -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        hang_diagnostics::poll(tab, ctx);
        if tab.pr_view.as_ref().is_some_and(|v| done(&v.packet)) {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the packet never settled".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn read_in(packet: &State) -> bool {
    packet.reading.as_ref().is_some_and(|r| r.result.is_some())
}

/// A branch that renames a file with an edit, adds a binary one, one with a token and one too
/// long, and makes a file executable.
fn repository(name: &str) -> Result<TestRepo, String> {
    let repo = TestRepo::new(name)?;
    let lines: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    repo.commit("old name.txt", &lines, "forty lines")?;
    repo.commit("run.sh", "echo\n", "script")?;
    repo.branch("topic", "main")?;
    repo.git(&["mv", "old name.txt", "new name.txt"])?;
    repo.commit(
        "new name.txt",
        &lines.replace("line 20\n", "line twenty\n"),
        "rename",
    )?;
    repo.git(&["update-index", "--chmod=+x", "run.sh"])?;
    repo.git(&["commit", "-q", "-m", "executable"])?;
    repo.commit("blob.bin", "a\0b", "binary")?;
    let token = format!("token ghp_{}\n", "a".repeat(36));
    repo.commit("config.txt", &token, "token")?;
    repo.commit("long.txt", &"x\n".repeat(10_001), "long")?;
    Ok(repo)
}

fn details(repo: &TestRepo) -> Result<PrDetails, String> {
    let mut d = PrDetails {
        number: 7,
        title: "Rename".into(),
        state: "OPEN".into(),
        url: "https://github.com/o/r/pull/7".into(),
        base_oid: repo.tip("main")?,
        head_oid: repo.tip("topic")?,
        ..Default::default()
    };
    d.extras.threads.push(Thread {
        id: "t".into(),
        path: "new name.txt".into(),
        line: Some(20),
        start_line: None,
        side: DiffSide::Right,
        outdated: false,
        resolved: false,
        can_resolve: false,
        can_unresolve: false,
        can_reply: false,
        comments: vec![ThreadComment {
            author: "bo".into(),
            body: "Why twenty?".into(),
            ..Default::default()
        }],
        starts_left: false,
        more_comments: false,
    });
    Ok(d)
}

/// Shows `details` as read by a new request.
fn show(tab: &mut RepoTab, repo: &TestRepo, details: PrDetails) -> Result<(), String> {
    let files = crate::git::diff_files(repo.path(), &details.base_oid, Some(&details.head_oid))?;
    let view = tab.pr_view.get_or_insert_with(|| PrView::new(7));
    view.request += 1;
    view.loading = false;
    view.files_request = view.request;
    view.files = Some(Ok(PrFiles {
        from: details.base_oid.clone(),
        to: details.head_oid.clone(),
        files,
    }));
    view.packet.asked(1_700_000_000);
    view.packet.answered();
    view.details = Some(Ok(details));
    Ok(())
}

fn prepared(tab: &RepoTab) -> Result<Arc<Prepared>, String> {
    let view = tab.pr_view.as_ref().ok_or("no page")?;
    let prepared = view.packet.prepared(view.packet_key());
    prepared.cloned().ok_or_else(|| "not read".into())
}

#[test]
fn the_changes_are_read_checked_and_saved() -> Result<(), String> {
    let repo = repository("packet save")?;
    // What this machine's drivers make of a file isn't what the packet says it holds.
    repo.git(&["config", "diff.shout.textconv", "tr a-z A-Z <"])?;
    std::fs::write(
        repo.path().join(".git/info/attributes"),
        "*.txt diff=shout\n",
    )
    .map_err(|e| e.to_string())?;
    let _root = hang_diagnostics::FixtureRoot(repo.path().to_path_buf());
    let ctx = hang_diagnostics::context();
    let mut tab =
        hang_diagnostics::live_tab(RepoTab::new_deferred(repo.path().to_path_buf(), &ctx));
    show(&mut tab, &repo, details(&repo)?)?;
    tab.read_packet(&ctx);
    settle(&mut tab, &ctx, read_in)?;
    let read = prepared(&tab)?;
    let file = |path: &str| {
        let found = read.patches.iter().find(|p| p.file.path == path);
        found.ok_or_else(|| format!("no {path}"))
    };
    assert_eq!(read.patches.len(), 5);
    let renamed = file("new name.txt")?;
    assert_eq!(renamed.file.old_path.as_deref(), Some("old name.txt"));
    // The hunk's header, ten lines on both sides, the line as it was and as it is.
    assert_eq!(renamed.lines.len(), 1 + 10 + 2 + 10);
    assert!(renamed.lines.iter().any(|l| l.text == "line twenty"));
    assert_eq!(file("blob.bin")?.omitted, Some(Omitted::Binary));
    assert_eq!(file("long.txt")?.omitted, Some(Omitted::TooLong));
    let mode = Some(("100644".to_owned(), "100755".to_owned()));
    assert_eq!(file("run.sh")?.mode, mode);
    let places: Vec<String> = read.findings.iter().map(|f| f.place()).collect();
    assert_eq!(places, ["config.txt:1"]);

    let target = repo.path().join("packet.html");
    std::fs::write(&target, "an earlier one").map_err(|e| e.to_string())?;
    tab.write_packet(target.clone(), &ctx);
    settle(&mut tab, &ctx, |packet| packet.saving.is_none())?;
    let page = std::fs::read_to_string(&target).map_err(|e| e.to_string())?;
    assert!(page.starts_with("<!DOCTYPE html>") && page.ends_with("</html>\n"));
    for text in [
        "line twenty",
        "Why twenty?",
        "2023-11-14 22:13 UTC",
        "File mode 100644",
    ] {
        assert!(page.contains(text), "{text}");
    }
    let said = tab.status.as_ref().ok_or("nothing said")?;
    assert!(said.0.contains("packet.html"), "{}", said.0);

    // A folder that isn't there: said, and the window can try again.
    tab.read_packet(&ctx);
    settle(&mut tab, &ctx, read_in)?;
    tab.write_packet(repo.path().join("none").join("packet.html"), &ctx);
    settle(&mut tab, &ctx, |packet| packet.saving.is_none())?;
    let view = tab.pr_view.as_ref().ok_or("no page")?;
    assert!(view.packet.error.is_some());
    Ok(())
}

#[test]
fn a_new_reading_of_the_pull_request_starts_over() -> Result<(), String> {
    let repo = repository("packet reread")?;
    let _root = hang_diagnostics::FixtureRoot(repo.path().to_path_buf());
    let ctx = hang_diagnostics::context();
    let mut tab =
        hang_diagnostics::live_tab(RepoTab::new_deferred(repo.path().to_path_buf(), &ctx));
    show(&mut tab, &repo, details(&repo)?)?;
    tab.read_packet(&ctx);
    settle(&mut tab, &ctx, read_in)?;
    let view = tab.pr_view.as_mut().ok_or("no page")?;
    view.packet.open = true;
    view.packet.accepted = true;
    view.loading = true;
    assert!(view.settled().is_none(), "saved while it is being read");
    show(&mut tab, &repo, details(&repo)?)?;
    assert!(prepared(&tab).is_err(), "an earlier reading would be saved");
    tab.read_packet(&ctx);
    let view = tab.pr_view.as_ref().ok_or("no page")?;
    assert!(!view.packet.accepted, "a yes for the earlier one counted");
    let stop = view
        .packet
        .reading
        .as_ref()
        .ok_or("not reading")?
        .stop
        .clone();
    // Other lines around the changes are another reading, and the one before it stops.
    tab.pr_view.as_mut().ok_or("no page")?.packet.context = 3;
    tab.read_packet(&ctx);
    assert!(stop.is_cancelled());
    settle(&mut tab, &ctx, read_in)?;
    let read = prepared(&tab)?;
    let renamed = read.patches.iter().find(|p| p.file.path == "new name.txt");
    assert_eq!(renamed.map(|p| p.lines.len()), Some(1 + 3 + 2 + 3));
    assert!(tab.close_pr_layer().is_none());
    assert!(matches!(tab.close_pr_layer(), Some(Action::ClosePr)));
    Ok(())
}

#[test]
fn what_a_closed_window_started_leaves_the_next_one_alone() -> Result<(), String> {
    let repo = repository("packet reopened")?;
    let _root = hang_diagnostics::FixtureRoot(repo.path().to_path_buf());
    let ctx = hang_diagnostics::context();
    let mut tab =
        hang_diagnostics::live_tab(RepoTab::new_deferred(repo.path().to_path_buf(), &ctx));
    show(&mut tab, &repo, details(&repo)?)?;
    // Closed and opened again: a second reading of the same, the first one stopped.
    for _ in 0..3 {
        tab.pr_view.as_mut().ok_or("no page")?.packet.close();
        tab.read_packet(&ctx);
    }
    settle(&mut tab, &ctx, read_in)?;
    prepared(&tab)?;

    let target = repo.path().join("packet.html");
    tab.write_packet(target.clone(), &ctx);
    let packet = &mut tab.pr_view.as_mut().ok_or("no page")?.packet;
    let first = packet.saving.clone().ok_or("not saving")?;
    packet.close();
    packet.open = true;
    tab.packet_saved(&first, Ok(target));
    let view = tab.pr_view.as_ref().ok_or("no page")?;
    assert!(view.packet.open, "closed by the save of the one before");
    assert!(tab.status.is_some());
    Ok(())
}

#[test]
fn the_window_asks_about_likely_secrets_before_it_saves() -> Result<(), String> {
    let repo = repository("packet window")?;
    let _root = hang_diagnostics::FixtureRoot(repo.path().to_path_buf());
    let ctx = hang_diagnostics::context();
    let mut tab =
        hang_diagnostics::live_tab(RepoTab::new_deferred(repo.path().to_path_buf(), &ctx));
    show(&mut tab, &repo, details(&repo)?)?;
    tab.read_packet(&ctx);
    settle(&mut tab, &ctx, read_in)?;
    let fonts = std::cell::Cell::new(false);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 800.0))
        .build_ui(|ui| {
            if !fonts.replace(true) {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            tab.pr_view_ui(ui, &mut Vec::new());
        });
    harness.run_steps(3);
    let button = "Export a review packet: this pull request as one HTML file";
    harness.get_by_label(button).click();
    harness.run_steps(5);
    if let Some(out) = std::env::var_os("PACKET_SHOT") {
        harness.render()?.save(out).map_err(|e| e.to_string())?;
    }
    harness.get_by_label("config.txt:1");
    let disabled = |harness: &Harness| {
        harness
            .get_by_label("Save as…")
            .accesskit_node()
            .is_disabled()
    };
    assert!(disabled(&harness));
    harness
        .get_by_label("I've looked at these places, and they may be shared")
        .click();
    harness.run_steps(3);
    assert!(!disabled(&harness));
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    drop(harness);
    let view = tab.pr_view.as_ref().ok_or("no page")?;
    assert!(!view.packet.open && !view.packet.accepted);
    Ok(())
}
