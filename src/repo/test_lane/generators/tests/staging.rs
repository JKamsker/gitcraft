//! What staging generated files does to an index that others stage in too.

use super::super::stage::steps;
use super::staged;
use crate::git::fixture::Repo;
use crate::git::{self, GeneratedFile};

fn changes(files: &[(char, &str)]) -> Vec<GeneratedFile> {
    (files.iter())
        .map(|(change, path)| GeneratedFile {
            path: (*path).to_owned(),
            change: *change,
        })
        .collect()
}

fn run_steps(repo: &Repo, steps: Vec<Vec<String>>) -> Result<(), String> {
    for step in steps {
        let step: Vec<&str> = step.iter().map(String::as_str).collect();
        repo.git(&step)?;
    }
    Ok(())
}

/// Two trees of one repository, the index at the first, with `files` as the first has them.
fn trees(
    repo: &Repo,
    from: &[(&str, &str)],
    to: &[(&str, &str)],
) -> Result<(String, String), String> {
    let mut made = Vec::new();
    for files in [to, from] {
        repo.git(&["read-tree", "--empty"])?;
        for (path, text) in files {
            std::fs::write(repo.path().join("blob"), text).map_err(|e| e.to_string())?;
            let blob = repo.git(&["hash-object", "-w", "blob"])?;
            let entry = format!("100644,{},{path}", blob.trim());
            repo.git(&["update-index", "--add", "--cacheinfo", &entry])?;
        }
        made.push(repo.git(&["write-tree"])?.trim().to_owned());
    }
    let from = made.pop().ok_or("no tree")?;
    Ok((from, made.pop().ok_or("no tree")?))
}

/// The commands that take `files` of the tree `to` into the index, and those that undo it.
fn picked(
    repo: &Repo,
    (from, to): (&str, &str),
    files: &[(char, &str)],
) -> Result<[Vec<Vec<String>>; 2], String> {
    let fingerprint = git::staged_fingerprint(repo.path(), "allowed")?;
    let key = git::StagedKey {
        tree: from.to_owned(),
        fingerprint,
    };
    let files = changes(files);
    let made = git::patch_of_generated(repo.path(), "allowed", (&key, to), &files)?;
    let patch = made.ok_or("the index is another one")?;
    Ok(steps(&git::save_patch_for(repo.path(), &patch)?))
}

#[test]
fn staging_takes_exactly_the_files_picked_and_nothing_when_one_was_staged_since()
-> Result<(), String> {
    let repo = Repo::new("generators-steps")?;
    let (from, to) = trees(
        &repo,
        &[("[x]", "1"), ("gone", "1"), ("rest", "1"), ("x", "1")],
        &[("[x]", "2"), ("new", "2"), ("rest", "2"), ("x", "2")],
    )?;
    // Announced only: git could take it neither in one step with the others nor back.
    std::fs::write(repo.path().join("new"), "mine").map_err(|e| e.to_string())?;
    repo.git(&["add", "-N", "new"])?;
    let files = [('M', "[x]"), ('D', "gone"), ('A', "new")];
    assert!(picked(&repo, (&from, &to), &files).is_err_and(|e| e.contains("new")));
    repo.git(&["rm", "-q", "--cached", "new"])?;
    let [take, undo] = picked(&repo, (&from, &to), &files)?;
    // Staged meanwhile, but none of what was picked: it stays.
    let blob = repo.git(&["hash-object", "-w", "new"])?;
    let mine = |path: &str| format!("100644,{},{path}", blob.trim());
    repo.git(&["update-index", "--add", "--cacheinfo", &mine("other")])?;
    run_steps(&repo, take.clone())?;
    // `[x]` is a name here, not a pattern: `x` stays.
    for (path, text) in [("x", "1"), ("rest", "1"), ("[x]", "2"), ("new", "2")] {
        assert_eq!(staged(&repo, path)?, text, "{path}");
    }
    assert!(staged(&repo, "gone").is_err());
    run_steps(&repo, undo.clone())?;
    assert!(staged(&repo, "new").is_err());
    assert_eq!(staged(&repo, "gone")?, "1");
    assert_eq!(staged(&repo, "other")?, "mine");
    // One of them staged by hand since: none is taken.
    repo.git(&["update-index", "--add", "--cacheinfo", &mine("new")])?;
    assert!(run_steps(&repo, take.clone()).is_err());
    assert_eq!(staged(&repo, "[x]")?, "1");
    assert_eq!(staged(&repo, "new")?, "mine");
    // Also when it is the generated content: undoing would take back what someone else staged.
    repo.git(&["rm", "-q", "--cached", "new"])?;
    run_steps(&repo, take.clone())?;
    repo.git(&["read-tree", &from])?;
    repo.git(&["reset", "-q", &to, "--", "[x]"])?;
    assert!(run_steps(&repo, take).is_err());
    assert!(staged(&repo, "new").is_err());
    // Made a program meanwhile: that is about something else, and stays.
    repo.git(&["read-tree", &from])?;
    let [take, undo] = picked(&repo, (&from, &to), &[('M', "x")])?;
    let blob = repo.git(&["rev-parse", ":x"])?;
    let program = format!("100755,{},x", blob.trim());
    repo.git(&["update-index", "--cacheinfo", &program])?;
    run_steps(&repo, take)?;
    assert_eq!(staged(&repo, "x")?, "2");
    run_steps(&repo, undo)?;
    assert!(repo.git(&["ls-files", "-s", "x"])?.starts_with("100755"));
    Ok(())
}

/// An index can't hold both `out/a` and `out/a/b`: one takes the place of the other, or neither
/// is touched.
#[test]
fn a_file_that_became_a_folder_is_staged_whole_or_not_at_all() -> Result<(), String> {
    let repo = Repo::new("generators-folder")?;
    let file = [("other", "1"), ("out/a", "1")];
    let folder = [("other", "1"), ("out/a/b", "2")];
    for (from, to, gone, new) in [
        (&file, &folder, "out/a", "out/a/b"),
        (&folder, &file, "out/a/b", "out/a"),
    ] {
        let (from, to) = trees(&repo, from, to)?;
        let alone = picked(&repo, (&from, &to), &[('A', new)]);
        assert!(alone.is_err_and(|e| e.contains(gone)), "{gone} not picked");
        let [take, undo] = picked(&repo, (&from, &to), &[('A', new), ('D', gone)])?;
        run_steps(&repo, take)?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), to);
        run_steps(&repo, undo)?;
        assert_eq!(repo.git(&["write-tree"])?.trim(), from);
    }
    // Something else in the folder that becomes a file, before and after the patch was made.
    let (from, to) = trees(&repo, &folder, &file)?;
    let files = [('A', "out/a"), ('D', "out/a/b")];
    let [take, _] = picked(&repo, (&from, &to), &files)?;
    std::fs::create_dir_all(repo.path().join("out/a")).map_err(|e| e.to_string())?;
    std::fs::write(repo.path().join("out/a/c"), "mine").map_err(|e| e.to_string())?;
    repo.git(&["add", "-N", "out/a/c"])?;
    let before = repo.git(&["ls-files", "-s"])?;
    assert!(run_steps(&repo, take).is_err());
    assert_eq!(repo.git(&["ls-files", "-s"])?, before);
    let refused = picked(&repo, (&from, &to), &files);
    assert!(refused.is_err_and(|e| e.contains("out/a/c")));
    Ok(())
}

/// The patch is written here, not by git.
#[test]
fn any_name_and_kind_of_file_is_staged_and_taken_back() -> Result<(), String> {
    let repo = Repo::new("generators-names")?;
    std::fs::write(repo.path().join("blob"), "text\n").map_err(|e| e.to_string())?;
    std::fs::write(repo.path().join("none"), "").map_err(|e| e.to_string())?;
    let text = repo.git(&["hash-object", "-w", "blob"])?;
    let none = repo.git(&["hash-object", "-w", "none"])?;
    let tree = |files: &[(&str, &str, &str)]| -> Result<String, String> {
        repo.git(&["read-tree", "--empty"])?;
        for (mode, blob, path) in files {
            let entry = format!("{mode},{},{path}", blob.trim());
            repo.git(&["update-index", "--add", "--cacheinfo", &entry])?;
        }
        Ok(repo.git(&["write-tree"])?.trim().to_owned())
    };
    let mut names = vec!["a b/c d", "über/文", "a/b/c", "x b/x", "[x]"];
    if cfg!(unix) {
        names.extend(["*", "q\"uo\\te", "tab\tnew\nline"]);
    }
    let (file, link, program) = ("100644", "120000", "100755");
    let mut before = vec![
        (file, &*text, "link"),
        (file, &text, "run"),
        (file, &text, "both"),
        (file, &none, "filled"),
        (file, &none, "empty-gone"),
        (link, &text, "unlinked"),
    ];
    let mut after = vec![
        (link, &*text, "link"),
        (program, &text, "run"),
        (program, &none, "both"),
        (file, &text, "filled"),
        (link, &text, "new-link"),
        (file, &none, "empty-new"),
        (file, &none, "unlinked"),
    ];
    for name in &names {
        after.push((file, &text, name));
    }
    before.push((program, &text, "gone b/gone"));
    let to = tree(&after)?;
    let from = tree(&before)?;
    let raw = repo.git(&[
        "diff-tree",
        "-r",
        "-z",
        "--name-status",
        "--no-renames",
        &from,
        &to,
    ])?;
    let fields: Vec<&str> = raw.split('\0').collect();
    let files = fields.as_chunks::<2>().0.iter();
    let files: Vec<(char, &str)> = files
        .map(|file| (file[0].chars().next().unwrap_or(' '), file[1]))
        .collect();
    assert_eq!(files.len(), 9 + names.len());
    let [take, undo] = picked(&repo, (&from, &to), &files)?;
    run_steps(&repo, take)?;
    assert_eq!(repo.git(&["write-tree"])?.trim(), to);
    run_steps(&repo, undo)?;
    assert_eq!(repo.git(&["write-tree"])?.trim(), from);
    Ok(())
}

/// More paths than one command line holds.
#[test]
fn thousands_of_files_are_staged_at_once() -> Result<(), String> {
    let repo = Repo::new("generators-many")?;
    let folder = "a-folder-of-generated-files".repeat(3);
    let paths: Vec<String> = (0..600).map(|n| format!("{folder}/{n:05}")).collect();
    std::fs::create_dir(repo.path().join(&folder)).map_err(|e| e.to_string())?;
    repo.git(&["read-tree", "--empty"])?;
    let from = repo.git(&["write-tree"])?.trim().to_owned();
    for path in &paths {
        std::fs::write(repo.path().join(path), path).map_err(|e| e.to_string())?;
    }
    repo.git(&["add", "-A"])?;
    let to = repo.git(&["write-tree"])?.trim().to_owned();
    repo.git(&["read-tree", &from])?;
    let files: Vec<(char, &str)> = paths.iter().map(|path| ('A', path.as_str())).collect();
    let [take, _] = picked(&repo, (&from, &to), &files)?;
    run_steps(&repo, take)?;
    assert_eq!(repo.git(&["write-tree"])?.trim(), to);
    Ok(())
}
