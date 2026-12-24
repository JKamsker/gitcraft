//! What someone else can reach of a manifest, and what stands in the way of opening one.

use super::tests::{Scratch, commit, git, manifest, text};
use super::*;

const URL: &str = "https://example.invalid/shop/backend.git";

#[test]
fn a_commit_only_an_unnamed_remote_has_is_not_published() -> Result<(), String> {
    let here = Scratch::new("reach remotes")?;
    let repo = here.repo("backend", URL)?;
    // A stick: its address stays out of the manifest, so nobody finds the commit by it.
    git(&repo, &["remote", "add", "usb", "/mnt/usb/backend.git"])?;
    git(&repo, &["update-ref", "refs/remotes/usb/main", "HEAD"])?;
    let pinned = pin(&repo)?;
    assert_eq!(pinned.repository.remotes.len(), 1);
    assert!(pinned.unpublished);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    assert!(!pin(&repo)?.unpublished);
    Ok(())
}

#[test]
fn a_submodules_commit_that_was_not_pushed_is_said() -> Result<(), String> {
    let here = Scratch::new("reach submodule")?;
    let sdk = here.repo("sdk", URL)?;
    let repo = here.repo("backend", URL)?;
    let source = sdk.to_string_lossy().into_owned();
    let allow = "protocol.file.allow=always";
    git(
        &repo,
        &["-c", allow, "submodule", "--quiet", "add", &source, "sdk"],
    )?;
    git(&repo, &["commit", "-qm", "submodule"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, [""; 0]);
    let inside = repo.join("sdk");
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.invalid")] {
        git(&inside, &["config", key, value])?;
    }
    commit(&inside, "only here")?;
    git(&repo, &["commit", "-qam", "pointer"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, ["sdk"]);
    // Not checked out, nothing is known of it.
    git(&repo, &["submodule", "--quiet", "deinit", "-f", "sdk"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, [""; 0]);
    Ok(())
}

#[test]
fn a_mirror_only_this_computer_uses_stays_out_and_is_no_obstacle() -> Result<(), String> {
    let here = Scratch::new("reach mirror")?;
    let theirs = here.repo("theirs", URL)?;
    let mirrored = [
        "config",
        "url.https://mirror.invalid/x/.insteadOf",
        "https://example.invalid/",
    ];
    git(&theirs, &mirrored)?;
    let made = manifest(&[&theirs])?;
    assert_eq!(made.repositories[0].remotes[0].url, URL);
    let found = resolve(&made, vec![theirs.clone()]);
    assert_eq!(found, [Found::Ready { repo: theirs }]);
    // A shorthand means nothing elsewhere: there the URL git makes of it is given.
    let short = here.repo("short", "shop:backend.git")?;
    let shorthand = [
        "config",
        "url.https://example.invalid/shop/.insteadOf",
        "shop:",
    ];
    git(&short, &shorthand)?;
    assert_eq!(pin(&short)?.repository.remotes[0].url, URL);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_hook_that_fails_does_not_undo_a_finished_worktree() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let here = Scratch::new("reach hook")?;
    let repo = here.repo("backend", URL)?;
    let made = manifest(&[&repo])?;
    let wanted = &made.repositories[0];
    let hook = repo.join(".git/hooks/post-checkout");
    std::fs::create_dir_all(repo.join(".git/hooks")).map_err(text)?;
    let write = |script: &str| {
        std::fs::write(&hook, script).map_err(text)?;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).map_err(text)
    };
    write("#!/bin/sh\necho 'git-lfs was not found' >&2\nexit 2\n")?;
    let folder = here.0.join("opened");
    let complaint = create(&repo, wanted, &folder)?;
    assert!(
        complaint.as_ref().is_some_and(|c| c.contains("git-lfs")),
        "{complaint:?}"
    );
    assert_eq!(git(&folder, &["rev-parse", "HEAD"])?, wanted.commit);
    // One that checks out something else: said, with where it is.
    commit(&repo, "two")?;
    write("#!/bin/sh\ngit update-ref --no-deref HEAD main\n")?;
    let folder = here.0.join("moved");
    let refused = create(&repo, wanted, &folder);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("moved")),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn a_clone_without_its_trees_is_ready() -> Result<(), String> {
    let here = Scratch::new("reach treeless")?;
    let source = here.repo("source", URL)?;
    git(&source, &["config", "uploadpack.allowFilter", "true"])?;
    let hash = "1234567890123456789012345678901234567890";
    let entry = format!("160000,{hash},sdk");
    git(&source, &["update-index", "--add", "--cacheinfo", &entry])?;
    std::fs::write(source.join(".gitmodules"), "").map_err(text)?;
    git(&source, &["add", ".gitmodules"])?;
    git(&source, &["commit", "-qm", "submodule"])?;
    let made = manifest(&[&source])?;
    assert_eq!(made.repositories[0].submodules.len(), 1);
    git(&source, &["rm", "-q", "--cached", "sdk"])?;
    commit(&source, "later")?;
    let clone = here.0.join("clone");
    let from = format!(
        "file://{}{}",
        if cfg!(windows) { "/" } else { "" },
        source.to_string_lossy().replace('\\', "/")
    );
    let to = clone.to_string_lossy().into_owned();
    git(&here.0, &["clone", "-q", "--filter=tree:0", &from, &to])?;
    assert_eq!(
        check(&clone, &made.repositories[0]),
        Found::Ready { repo: clone }
    );
    Ok(())
}

#[test]
fn what_is_saved_can_be_opened_and_what_is_wrong_is_said_shortly() -> Result<(), String> {
    let here = Scratch::new("reach limits")?;
    let one = |name: &str| Repository {
        name: name.into(),
        commit: "a".repeat(40),
        branch: None,
        remotes: Vec::new(),
        submodules: Vec::new(),
    };
    let long = "n".repeat(MAX_NAME);
    let file = here.0.join(FILE_NAME);
    let alike = assemble("Shop", None, [one(&long), one(&long)]);
    write(&file, &alike)?;
    assert_eq!(read(&file)?, alike);
    let before = std::fs::read(&file).map_err(text)?;
    let many = (0..=MAX_REPOSITORIES).map(|n| one(&format!("r{n}")));
    assert!(write(&file, &assemble("Shop", None, many)).is_err());
    assert_eq!(std::fs::read(&file).map_err(text)?, before, "left alone");

    let huge = "A".repeat(500_000);
    for repositories in [
        format!("\"{huge}\""),
        format!(r#"[{{"name": "{huge}", "commit": "x"}}]"#),
        format!(r#"[{{"name": "a", "commit": "{huge}"}}]"#),
    ] {
        let whole = format!(
            r#"{{"format": "gitcraft-workspace", "version": 1, "name": "x", "repositories": {repositories}}}"#
        );
        let said = file::parse(whole.as_bytes()).err().ok_or("taken")?;
        assert!(said.chars().count() < 400, "{}", said.len());
    }
    Ok(())
}
