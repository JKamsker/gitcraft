//! What is read of files whose names git takes or writes in its own way.

use super::read::prepare;
use super::*;
use crate::git::stack::test_repo::TestRepo;

fn read(repo: &TestRepo) -> Result<Prepared, String> {
    let (from, to) = (repo.tip("main")?, repo.tip("topic")?);
    let files = PrFiles {
        files: crate::git::diff_files(repo.path(), &from, Some(&to))?,
        from,
        to,
    };
    let (done, stop) = (AtomicUsize::new(0), Cancellation::default());
    prepare(repo.path(), &PrDetails::default(), &files, 3, &done, &stop)
}

/// The added and removed lines of a file, `None` when it isn't there.
fn changes<'a>(read: &'a Prepared, path: &str) -> Option<Vec<&'a str>> {
    let patch = read.patches.iter().find(|p| p.file.path == path)?;
    let changed = patch.lines.iter().map(|line| line.raw.as_str());
    let changed = changed.filter(|line| line.starts_with(['+', '-']));
    Some(changed.collect())
}

#[test]
fn a_file_a_folder_took_the_place_of_holds_its_own_changes_only() -> Result<(), String> {
    let repo = TestRepo::new("packet folder")?;
    let body: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    repo.commit("lib", "a stand-in\n", "a file")?;
    repo.commit("main", &body, "another")?;
    repo.branch("topic", "main")?;
    repo.git(&["rm", "-q", "lib"])?;
    repo.git(&["mv", "main", "moved"])?;
    for folder in ["lib", "main"] {
        std::fs::create_dir(repo.path().join(folder)).map_err(|e| e.to_string())?;
    }
    repo.git(&["mv", "moved", "main/main.x"])?;
    repo.commit("main/other", "other\n", "a folder for main")?;
    let token = format!("ghp_{}\n", "a".repeat(36));
    repo.commit("lib/a", "a\n", "a folder for lib")?;
    repo.commit("lib/b", &token, "with a token")?;

    let read = read(&repo)?;
    assert_eq!(changes(&read, "lib"), Some(vec!["-a stand-in"]));
    assert_eq!(changes(&read, "lib/a"), Some(vec!["+a"]));
    assert_eq!(changes(&read, "main/main.x"), Some(vec![]));
    assert_eq!(changes(&read, "main/other"), Some(vec!["+other"]));
    let places: Vec<String> = read.findings.iter().map(|f| f.place()).collect();
    assert_eq!(places, ["lib/b:1"], "listed where it is, once");
    Ok(())
}

#[cfg(unix)]
#[test]
fn no_name_loses_its_changes_unsaid() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let repo = TestRepo::new("packet names")?;
    repo.commit("first", "1\n", "first")?;
    repo.branch("topic", "main")?;
    let names = ["ü b.txt", "a\"q\\.txt", "tab\there\u{1}", "*", ":(top)x"];
    for name in names {
        std::fs::write(repo.path().join(name), "new\n").map_err(|e| e.to_string())?;
    }
    repo.git(&["add", "-A"])?;
    repo.git(&["commit", "-q", "-m", "names"])?;
    let found = read(&repo)?;
    for name in names {
        assert_eq!(changes(&found, name), Some(vec!["+new"]), "{name}");
    }

    // One that isn't UTF-8 can't be asked for by the name git::run gives it.
    let bytes = std::ffi::OsStr::from_bytes(b"caf\xe9");
    if std::fs::write(repo.path().join(bytes), "new\n").is_err() {
        return Ok(()); // This file system has no such names.
    }
    repo.git(&["add", "-A"])?;
    repo.git(&["commit", "-q", "-m", "bytes"])?;
    let found = read(&repo)?;
    let patch = found
        .patches
        .iter()
        .find(|p| p.file.path.starts_with("caf"));
    assert_eq!(
        patch.and_then(|p| p.omitted),
        Some(super::read::Omitted::Unread)
    );
    Ok(())
}
