//! The ledger's file: what is saved is read again, and never written over unseen.

use super::*;
use crate::git::fixture::Repo;

fn entry(purpose: &str) -> Entry {
    Entry {
        purpose: purpose.to_owned(),
        commit: "1".repeat(40),
        ..Entry::default()
    }
}

#[test]
fn what_is_saved_is_read_again_from_every_worktree() -> Result<(), String> {
    let repo = Repo::new("ledger-store")?;
    repo.commit("base", &[("a.txt", Some("a\n"))])?;
    let empty = load(repo.path())?;
    assert_eq!((&empty.ledger, &empty.raw), (&Ledger::default(), &None));
    let mut ledger = Ledger::default();
    ledger.put(entry("first"));
    ledger.put(entry("second"));
    ledger.put(Entry {
        id: 1,
        status: Status::Proposed,
        ..entry("first, better")
    });
    let saved = save(&empty, ledger)?;
    let ids: Vec<(u64, &str)> = saved
        .ledger
        .entries
        .iter()
        .map(|e| (e.id, e.purpose.as_str()))
        .collect();
    assert_eq!(ids, [(1, "first, better"), (2, "second")]);
    let other = repo.path().join("other tree");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        &other.to_string_lossy(),
    ])?;
    assert_eq!(load(&other)?, saved);
    assert!(
        repo.path()
            .join(".git/gitcraft/patch-ledger.json")
            .is_file()
    );
    // Nothing beside it is left.
    let left = std::fs::read_dir(repo.path().join(".git/gitcraft")).map_err(|e| e.to_string())?;
    assert_eq!(left.count(), 1);
    Ok(())
}

#[test]
fn changes_name_a_commit_there_is_and_only_once() -> Result<(), String> {
    let repo = Repo::new("ledger-change")?;
    let one = repo.commit("one", &[("a.txt", Some("a\n"))])?;
    let two = repo.commit("two", &[("a.txt", Some("b\n"))])?;
    let at = |id, commit: &str| {
        Change::Put(Entry {
            id,
            commit: commit.to_owned(),
            ..entry("why")
        })
    };
    let empty = load(repo.path())?;
    assert!(change(repo.path(), &empty, at(0, "nowhere")).is_err());
    assert!(change(repo.path(), &empty, at(0, "--all")).is_err());
    let first = change(repo.path(), &empty, at(0, &format!(" {} ", &one[..9])))?;
    assert_eq!(first.ledger.entries[0].commit, one);
    assert!(change(repo.path(), &first, at(0, &one)).is_err());
    let both = change(repo.path(), &first, at(0, "main"))?;
    assert_eq!(both.ledger.entries[1].commit, two);
    // One whose commit is gone stays, and can be written about.
    let commit = "1".repeat(40);
    let gone = change(
        repo.path(),
        &both,
        Change::Follow {
            id: 1,
            commit: commit.clone(),
        },
    )?;
    let kept = change(repo.path(), &gone, at(1, &commit))?;
    assert_eq!(kept.ledger.entries[0].purpose, "why");
    let left = change(repo.path(), &kept, Change::Remove(1))?;
    let upstream = Change::Upstream(Some("refs/heads/main".into()));
    let last = change(repo.path(), &left, upstream)?;
    assert_eq!(
        (last.ledger.entries.len(), last.ledger.entries[0].id),
        (1, 2)
    );
    assert_eq!(load(repo.path())?, last);
    Ok(())
}

#[test]
fn a_change_made_elsewhere_is_never_overwritten() -> Result<(), String> {
    let repo = Repo::new("ledger-race")?;
    let (one, two) = (load(repo.path())?, load(repo.path())?);
    let mut ledger = Ledger::default();
    ledger.put(entry("one"));
    let saved = save(&one, ledger.clone())?;
    let refused = save(&two, Ledger::default());
    assert_eq!(
        refused.err().as_deref(),
        Some(crate::i18n::text("patch-ledger-error-changed"))
    );
    assert_eq!(load(repo.path())?, saved);
    // Removed meanwhile: that is a change too.
    std::fs::remove_file(&saved.file).map_err(|e| e.to_string())?;
    assert!(save(&saved, ledger).is_err());
    Ok(())
}

#[test]
fn a_file_that_cant_be_read_is_an_error_and_stays() -> Result<(), String> {
    let repo = Repo::new("ledger-damaged")?;
    let file = load(repo.path())?.file;
    std::fs::create_dir_all(file.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    for text in [
        "",
        "{\"entries\": []}",
        "{\"version\": 2, \"entries\": []}",
        "{\"version\": 1, \"entries\": [{\"id\": 1}]}",
        "{\"version\": 1, \"entries\": [{\"id\": 1, \"purpose\": \"\", \"commit\": \"\", \
         \"status\": \"else\"}]}",
    ] {
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        assert!(load(repo.path()).is_err(), "{text}");
        let now = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        assert_eq!(now, text);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn the_script_for_another_machine_writes_it_whole() -> Result<(), String> {
    use std::process::{Command, Stdio};
    let repo = Repo::new("ledger-script")?;
    let file = repo.path().join("it's new/patch-ledger.json");
    for text in ["one\n", "two\n"] {
        let mut child = Command::new("sh")
            .args(["-c", &write_script(&file.to_string_lossy())])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdin = child.stdin.take().ok_or("no input")?;
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
        drop(stdin);
        assert!(child.wait().map_err(|e| e.to_string())?.success());
        let now = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        assert_eq!(now, text);
    }
    let folder = file.parent().ok_or("no folder")?;
    let left = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
    assert_eq!(left.count(), 1);
    Ok(())
}
