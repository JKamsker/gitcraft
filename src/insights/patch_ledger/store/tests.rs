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
        let entry = Entry {
            id,
            commit: commit.to_owned(),
            ..entry("why")
        };
        Change::Put {
            was: Box::new(entry.clone()),
            entry: Box::new(entry),
        }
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
    let follow = |was: &str, commit: &str| Change::Follow {
        id: 1,
        was: was.to_owned(),
        commit: commit.to_owned(),
    };
    let gone = change(repo.path(), &both, follow(&one, &"1".repeat(40)))?;
    // What was found of the commit written down before says nothing of the one now.
    assert!(change(repo.path(), &gone, follow(&one, &"2".repeat(40))).is_err());
    assert!(change(repo.path(), &gone, follow(&"1".repeat(40), &two)).is_err());
    let was = gone.ledger.entries[0].clone();
    let better = Entry {
        purpose: "better".into(),
        ..was.clone()
    };
    let kept = change(
        repo.path(),
        &gone,
        Change::Put {
            entry: Box::new(better),
            was: Box::new(was),
        },
    )?;
    assert_eq!(kept.ledger.entries[0].purpose, "better");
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
        // An entry without a number, two with the same, and one no other can follow.
        "{\"version\": 1, \"entries\": [{\"id\": 0, \"purpose\": \"\", \"commit\": \"\"}]}",
        "{\"version\": 1, \"entries\": [{\"id\": 1, \"purpose\": \"\", \"commit\": \"\"}, \
         {\"id\": 1, \"purpose\": \"\", \"commit\": \"\"}]}",
        "{\"version\": 1, \"entries\": [], \"last_id\": 18446744073709551615}",
    ] {
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        assert!(load(repo.path()).is_err(), "{text}");
        let now = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        assert_eq!(now, text);
    }
    Ok(())
}

#[test]
fn an_entry_changed_while_its_form_was_open_is_not_overwritten() -> Result<(), String> {
    let repo = Repo::new("ledger-stale-form")?;
    let one = repo.commit("one", &[("a.txt", Some("a\n"))])?;
    let two = repo.commit("two", &[("a.txt", Some("b\n"))])?;
    let put = |entry: Entry, was: &Entry| Change::Put {
        entry: Box::new(entry),
        was: Box::new(was.clone()),
    };
    let new = |commit: &str| Entry {
        commit: commit.to_owned(),
        ..entry("why")
    };
    let first = change(repo.path(), &load(repo.path())?, put(new(&one), &new(&one)))?;
    let opened = first.ledger.entries[0].clone();
    let edited = Entry {
        purpose: "mine".into(),
        ..opened.clone()
    };
    // Elsewhere it is taken out, and another written down, which gets an id of its own.
    let none = change(repo.path(), &first, Change::Remove(opened.id))?;
    let other = change(repo.path(), &none, put(new(&two), &new(&two)))?;
    assert_eq!(other.ledger.entries[0].id, 2);
    // Read again since, the ledger still isn't what the form was opened with.
    let now = load(repo.path())?;
    let refused = change(repo.path(), &now, put(edited.clone(), &opened));
    let why = crate::i18n::text("patch-ledger-error-entry");
    assert_eq!(refused.err().as_deref(), Some(why));
    // Nor is one that was edited elsewhere.
    let there = other.ledger.entries[0].clone();
    let theirs = Entry {
        test: "theirs".into(),
        ..there.clone()
    };
    let now = change(repo.path(), &now, put(theirs, &there))?;
    let mine = Entry {
        link: "mine".into(),
        ..there.clone()
    };
    assert!(change(repo.path(), &now, put(mine, &there)).is_err());
    assert_eq!(load(repo.path())?, now);
    Ok(())
}
