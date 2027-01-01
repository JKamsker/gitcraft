//! What a reset takes along besides ignored files: a submodule a file takes the place of, a link,
//! and what only the index has.
use super::*;
use crate::git::stack::test_repo::TestRepo;

fn write(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|e| e.to_string())
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

fn reset(repo: &TestRepo, to: &str) -> Result<String, String> {
    let plan = OperationPlan::default().git(&["reset", "--keep", to]);
    run_steps(repo.path(), &plan.encode(), OpKind::plain(), None).0
}

/// `file` in the first commit (returned); in the second, the submodule `lib ü` instead, whose
/// repository is in this one's where `absorbed`.
fn submodule(name: &str, file: &str, absorbed: bool) -> Result<(TestRepo, String), String> {
    let repo = TestRepo::new(&format!("reset submodule {name}"))?;
    let old = repo.commit(file, "theirs\n", "file")?;
    repo.git(&["rm", "-q", "-r", "lib ü"])?;
    let lib = repo.path().join("lib ü");
    std::fs::create_dir_all(&lib).map_err(|e| e.to_string())?;
    let sub = |args: &[&str]| repo.git(&[&["-C", "lib ü"], args].concat());
    sub(&["init", "-q"])?;
    write(&lib.join(".gitignore"), "*.secret\n")?;
    write(&lib.join("code.txt"), "code\n")?;
    sub(&["add", "--all"])?;
    sub(&[
        "-c",
        "user.name=Zoë",
        "-c",
        "user.email=zoe@example.org",
        "commit",
        "-q",
        "-m",
        "lib",
    ])?;
    write(
        &repo.path().join(".gitmodules"),
        "[submodule \"lib\"]\n\tpath = lib ü\n\turl = ./nowhere\n",
    )?;
    repo.git(&["add", "--all"])?;
    if absorbed {
        repo.git(&["submodule", "absorbgitdirs"])?;
    }
    repo.git(&["commit", "-q", "-m", "submodule"])?;
    Ok((repo, old))
}

#[test]
fn a_submodule_a_file_replaces_is_kept_while_it_holds_something() -> Result<(), String> {
    for name in ["local.secret", "new.txt", "code.txt"] {
        let (repo, old) = submodule("file", "lib ü", true)?;
        let mine = repo.path().join("lib ü").join(name);
        write(&mine, "mine\n")?;
        let refused = reset(&repo, &old);
        assert!(
            refused.as_ref().is_err_and(|e| e.contains("lib ü")),
            "{name}: {refused:?}"
        );
        assert_eq!(read(&mine), "mine\n");
    }
    // All of it is committed, in a repository that stays.
    let (repo, old) = submodule("file", "lib ü", true)?;
    reset(&repo, &old)?;
    assert_eq!(read(&repo.path().join("lib ü")), "theirs\n");
    // Its commits are in the folder itself.
    let (repo, old) = submodule("file", "lib ü", false)?;
    assert!(reset(&repo, &old).is_err());
    assert!(repo.path().join("lib ü/.git").is_dir());
    Ok(())
}

/// A folder that takes its place only takes what has the same name.
#[test]
fn a_submodule_a_folder_replaces_loses_only_what_is_in_the_way() -> Result<(), String> {
    for (name, lost) in [("local.secret", true), ("other.secret", false)] {
        let (repo, old) = submodule("folder", "lib ü/local.secret", true)?;
        let mine = repo.path().join("lib ü").join(name);
        write(&mine, "mine\n")?;
        let done = reset(&repo, &old);
        assert_eq!(done.is_err(), lost, "{name}: {done:?}");
        assert_eq!(read(&mine), "mine\n");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_to_the_same_content_is_not_the_same() -> Result<(), String> {
    let repo = TestRepo::new("reset link")?;
    let old = repo.commit("settings", "theirs\n", "settings")?;
    repo.git(&["rm", "-q", "settings"])?;
    repo.commit(".gitignore", "settings\nshared\n", "ignored")?;
    write(&repo.path().join("shared"), "theirs\n")?;
    let link = repo.path().join("settings");
    std::os::unix::fs::symlink("shared", &link).map_err(|e| e.to_string())?;
    assert!(reset(&repo, &old).is_err());
    assert!(link.is_symlink());
    Ok(())
}

#[test]
fn a_version_only_the_index_has_holds_a_reset_back() -> Result<(), String> {
    let repo = TestRepo::new("reset staged")?;
    let old = repo.commit("a ü.txt", "one\n", "one")?;
    repo.commit("b.txt", "b\n", "two")?;
    let file = repo.path().join("a ü.txt");
    write(&file, "staged\n")?;
    repo.git(&["add", "a ü.txt"])?;
    write(&file, "later\n")?;
    let refused = reset(&repo, &old);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("a ü.txt")),
        "{refused:?}"
    );
    assert_eq!(repo.git(&["show", ":a ü.txt"])?.trim(), "staged");
    // On disk too, it stays there.
    write(&file, "staged\n")?;
    reset(&repo, &old)?;
    assert_eq!(read(&file), "staged\n");
    assert_eq!(repo.tip("HEAD")?, old);
    Ok(())
}
