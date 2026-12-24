/// A tab on `dir` whose timeline ends with the entry `label`, not saved yet.
fn tab_with_entry(dir: &Path, label: &str) -> RepoTab {
    let mut tab = RepoTab::new_deferred(dir.to_owned(), &egui::Context::default());
    tab.timeline.loaded = true;
    tab.timeline.push(super::Entry {
        id: 0,
        parent: None,
        time: 0,
        label: label.to_owned(),
        origin: Origin::Gitcraft,
        before: super::RefState::default(),
        after: super::RefState::default(),
        files: Vec::new(),
        files_total: 0,
        undo: None,
        redo_child: None,
        receipt: None,
    });
    tab
}

/// A folder no repository is in and the file of its timeline, without what an interrupted run
/// of the tests may have left there.
fn no_timeline(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("gitcraft tl ü {name}-{}", std::process::id()));
    let file = store::file(&dir).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&file);
    let _ = std::fs::remove_file(&file);
    (dir, file)
}

fn last_label(saved: Result<store::Saved, String>) -> Option<String> {
    saved.ok()?.entries.last().map(|e| e.label.clone())
}

/// Closing a tab once an operation is recorded keeps it: a tab opened on the folder before the
/// write is done reads what the closed one asked for, not the older file, which would make the
/// operation look like a change made elsewhere.
#[test]
fn a_tab_opened_before_the_last_write_is_done_reads_what_it_writes() {
    let (dir, file) = no_timeline("asked");
    let ctx = egui::Context::default();
    let mut tab = tab_with_entry(&dir, "Commit");
    // The write is captured here, as if no worker had come to it when the tab closed.
    let ((), jobs) = crate::repo::messages::record_jobs(|| tab.save_timeline(&ctx));
    drop(tab);
    let before_file = file.exists();
    let reopened = last_label(store::load(&dir));
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        let _ = job();
    }
    let written = last_label(store::on_disk(&dir));

    // Quitting instead: what no worker wrote is written then.
    let mut tab = tab_with_entry(&dir, "Rebase");
    let ((), jobs) = crate::repo::messages::record_jobs(|| tab.save_timeline(&ctx));
    drop((tab, jobs));
    store::write_all_asked();
    let quit = last_label(store::on_disk(&dir));
    let _ = std::fs::remove_file(&file);

    assert!(!before_file, "the write was not captured");
    assert_eq!(reopened.as_deref(), Some("Commit"));
    assert_eq!(written.as_deref(), Some("Commit"));
    assert_eq!(quit.as_deref(), Some("Rebase"));
}

/// A write that failed is newer than the file all the same: it is what is read, and it can be
/// tried again.
#[test]
fn a_failed_write_is_kept_and_tried_again() {
    let (dir, file) = no_timeline("failed");
    // Nothing can be moved over a folder with something in it.
    let _ = std::fs::create_dir_all(file.join("in the way"));
    let tab = tab_with_entry(&dir, "Commit");
    let asked = store::ask(&dir, store::Saved::of(&tab.timeline, &dir));
    let failed = store::write_asked(&file);
    let read = last_label(store::load(&dir));
    let _ = std::fs::remove_dir_all(&file);
    let retried = store::write_asked(&file);
    let written = last_label(store::on_disk(&dir));
    let _ = std::fs::remove_file(&file);

    assert_eq!(asked.as_deref(), Some(file.as_path()));
    assert!(failed.is_err());
    assert_eq!(retried, Ok(()));
    assert_eq!(read.as_deref(), Some("Commit"));
    assert_eq!(written.as_deref(), Some("Commit"));
}

/// The write itself outlives the tab: more tabs than there are workers save and close at once,
/// so some writes are still queued when their tab's other work is cancelled.
#[test]
fn closing_a_tab_does_not_drop_its_queued_write() {
    let ctx = egui::Context::default();
    let files: Vec<PathBuf> = (0..crate::tasks::WORKERS * 4)
        .map(|n| {
            let (dir, file) = no_timeline(&format!("closing-{n}"));
            let mut tab = tab_with_entry(&dir, "Commit");
            tab.save_timeline(&ctx);
            file
        })
        .collect();
    let start = Instant::now();
    let missing = || files.iter().filter(|f| !f.exists()).count();
    while missing() > 0 && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let left = missing();
    for file in &files {
        let _ = std::fs::remove_file(file);
    }
    assert_eq!(left, 0, "writes dropped with their tab");
}

/// An operation recorded as its tab closed is saved without its commits kept from gc: the next
/// tab on the folder keeps them, and lets go of what no entry needs.
#[test]
fn opening_a_folder_keeps_the_commits_a_closed_tab_did_not() {
    let dir = repo("keeper");
    let ctx = egui::Context::default();
    let key = store::key(&dir);
    let mut tab = open(&dir, &ctx);
    commit(&mut tab, &ctx, "a.txt", "Add a");
    let id = tab.timeline.current_entry().map_or(0, |e| e.id);
    let kept = wait(&mut tab, &ctx, |t| {
        keeper_exists(&t.path, id)
            && store::on_disk(&t.path)
                .is_ok_and(|s| s.entries.last().is_some_and(|e| !e.files.is_empty()))
    });
    drop(tab);
    // As if the tab had closed before that ran.
    git_ok(&dir, &["update-ref", "-d", &snapshot::ref_name(&key, id)]);
    git_ok(&dir, &["update-ref", &snapshot::ref_name(&key, 999), "HEAD"]);

    let mut again = open(&dir, &ctx);
    let restored = wait(&mut again, &ctx, |t| {
        keeper_exists(&t.path, id) && !keeper_exists(&t.path, 999)
    });
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(kept, "the entry was never kept and saved");
    assert!(restored, "the commits are still not kept");
}
