use super::*;
use std::os::unix::fs::PermissionsExt;

/// A Git that prints its arguments, one to a line, and before 2.44 if `old`.
fn fake_git(name: &str, old: bool) -> Result<(tempfile::TempDir, PathBuf), String> {
    let root = tempfile::tempdir().map_err(|e| e.to_string())?;
    let git = root.path().join(name);
    let refuse = "[ \"$1\" = --no-lazy-fetch ] && { echo 'unknown option' >&2; exit 129; }\n";
    let script = format!(
        "#!/bin/sh\n{}for a do [ \"$a\" = config ] && exit 1; done\nprintf '%s\\n' \"$@\"\n",
        if old { refuse } else { "" },
    );
    std::fs::write(&git, script).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    Ok((root, git))
}

fn lines(program: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let out = String::from_utf8_lossy(&out.stdout);
    Ok(out.lines().map(str::to_owned).collect())
}

#[test]
fn an_old_git_is_run_through_a_wrapper_without_the_option() -> Result<(), String> {
    let (root, git) = fake_git("it's git", true)?;
    assert!(is_old(&git));
    let folder = install(&git, &root.path().join("home")).ok_or("no wrapper")?;
    let wrapper = folder.join("git");
    let read = [
        "--no-lazy-fetch",
        "-C",
        "a b",
        "rev-parse",
        "--show-toplevel",
    ];
    assert!(lines(&git, &read).is_err());
    assert_eq!(lines(&wrapper, &read)?, read[1..]);
    assert_eq!(lines(&wrapper, &["fetch", "origin"])?, ["fetch", "origin"]);
    // Found first, whatever else the PATH has.
    let path = first(&folder, OsStr::new("/usr/bin:/bin")).ok_or("no PATH")?;
    assert_eq!(super::super::executable_in("git", &path), Some(wrapper));
    Ok(())
}

#[test]
fn a_git_that_knows_the_option_needs_no_wrapper() -> Result<(), String> {
    let (_root, git) = fake_git("git", false)?;
    assert!(!is_old(&git));
    assert_eq!(wrapper_folder(&git), None);
    // Nor does one that isn't there.
    assert!(!is_old(Path::new("/nowhere/git")));
    Ok(())
}

/// What gitcraft reads first of a repository works with the Git installed here, however old.
#[test]
fn the_installed_git_reads_a_repository() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|e| e.to_string())?;
    let repo = root.path().canonicalize().map_err(|e| e.to_string())?;
    crate::git::init(&repo)?;
    assert_eq!(crate::git::toplevel(&repo)?, repo);
    Ok(())
}
