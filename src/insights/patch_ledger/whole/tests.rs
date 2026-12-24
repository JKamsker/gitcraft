//! Writers at once, on this machine and by the script for another.

use super::*;
use crate::git::fixture::Repo;

fn holds(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| e.to_string())
}

fn names(file: &Path) -> Result<Vec<String>, String> {
    let folder = file.parent().ok_or("no folder")?;
    let list = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = list
        .filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
        .collect();
    names.sort();
    Ok(names)
}

#[test]
fn of_many_writers_that_read_the_same_one_wins() -> Result<(), String> {
    let repo = Repo::new("ledger-writers")?;
    let file = repo.path().join("new/ledger.json");
    let write = |n: usize| replace(&file, None, format!("{n}\n").as_bytes()).is_ok();
    let write = &write;
    let won: Vec<bool> = std::thread::scope(|scope| {
        let writers: Vec<_> = (0..8).map(|n| scope.spawn(move || write(n))).collect();
        let done = writers.into_iter().map(|w| w.join().unwrap_or(false));
        done.collect()
    });
    let winner = won.iter().position(|won| *won).ok_or("none won")?;
    assert_eq!(won.iter().filter(|won| **won).count(), 1);
    assert_eq!(holds(&file)?, format!("{winner}\n"));
    assert_eq!(names(&file)?, ["ledger.json"]);
    Ok(())
}

#[test]
fn a_lock_left_behind_is_named_and_stays() -> Result<(), String> {
    let repo = Repo::new("ledger-locked")?;
    let file = repo.path().join("new/ledger.json");
    replace(&file, None, b"one")?;
    let lock = repo.path().join("new/ledger.json.lock");
    std::fs::write(&lock, "").map_err(|e| e.to_string())?;
    let refused = replace(&file, Some(b"one"), b"two").err();
    assert!(refused.is_some_and(|e| e.contains("ledger.json.lock")));
    assert_eq!(holds(&file)?, "one");
    assert!(lock.is_file());
    Ok(())
}

#[cfg(unix)]
#[test]
fn the_script_for_another_machine_does_the_same() -> Result<(), String> {
    use std::process::{Command, Stdio};
    let repo = Repo::new("ledger-script")?;
    let file = repo.path().join("it's new/patch-ledger.json");
    let run = |old: Option<&str>, new: &str| -> Result<Option<i32>, String> {
        let script = script(&file.to_string_lossy(), old.map(str::len), 4.max(new.len()));
        let mut child = Command::new("sh")
            .args(["-c", &script])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdin = child.stdin.take().ok_or("no input")?;
        stdin
            .write_all(format!("{}{new}", old.unwrap_or_default()).as_bytes())
            .map_err(|e| e.to_string())?;
        drop(stdin);
        Ok(child.wait().map_err(|e| e.to_string())?.code())
    };
    assert_eq!(run(Some("none"), "zero\n")?, Some(CHANGED));
    // Input cut short is never written.
    assert_eq!(run(None, "cut")?, Some(1));
    assert_eq!(run(None, "one\n")?, Some(0));
    assert_eq!(run(Some("one\n"), "two\n")?, Some(0));
    assert_eq!(holds(&file)?, "two\n");
    // Another length, the same length, a part of it, or none at all.
    for old in [Some("two\nmore"), Some("one\n"), Some("tw"), None] {
        assert_eq!(run(old, "three\n")?, Some(CHANGED), "{old:?}");
    }
    assert_eq!(holds(&file)?, "two\n");
    assert_eq!(names(&file)?, ["patch-ledger.json"]);
    // This machine's writers and that one's heed the same lock.
    let lock = lock_name(&file.to_string_lossy());
    std::fs::write(&lock, "").map_err(|e| e.to_string())?;
    assert_eq!(run(Some("two\n"), "three\n")?, Some(LOCKED));
    assert_eq!(
        names(&file)?,
        ["patch-ledger.json", "patch-ledger.json.lock"]
    );
    Ok(())
}
