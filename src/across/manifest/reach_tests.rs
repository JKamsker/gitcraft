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
    // Nor has a checkout without the commit it from anywhere.
    let pointer = format!("160000,{},sdk", "3".repeat(40));
    git(&repo, &["update-index", "--cacheinfo", &pointer])?;
    git(&repo, &["commit", "-qm", "unknown"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, ["sdk"]);
    // Not checked out, nothing is known of it.
    git(&repo, &["submodule", "--quiet", "deinit", "-f", "sdk"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, [""; 0]);
    Ok(())
}

/// `URL`'s neighbour, as a submodule of the repository there.
#[test]
fn only_the_place_a_submodule_is_said_to_come_from_counts() -> Result<(), String> {
    let here = Scratch::new("reach submodule source")?;
    let repo = here.repo("backend", URL)?;
    let sdk = here.repo("backend/sdk", "git@example.invalid:shop/sdk.git")?;
    let modules = "[submodule \"sdk\"]\n\tpath = sdk\n\turl = ../sdk.git\n";
    std::fs::write(repo.join(".gitmodules"), modules).map_err(text)?;
    git(&repo, &["add", ".gitmodules", "sdk"])?;
    git(&repo, &["commit", "-qm", "submodule"])?;
    git(&sdk, &["remote", "add", "usb", "/mnt/usb/sdk.git"])?;
    git(&sdk, &["update-ref", "refs/remotes/usb/main", "HEAD"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, ["sdk"]);
    git(&sdk, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, [""; 0]);
    // Nor does the stick count when it is the only remote left.
    git(&sdk, &["remote", "remove", "origin"])?;
    assert_eq!(pin(&repo)?.unpublished_submodules, ["sdk"]);
    Ok(())
}

#[test]
fn a_submodule_commit_without_an_address_is_recorded_all_the_same() -> Result<(), String> {
    let here = Scratch::new("reach gitlink")?;
    let repo = here.repo("backend", URL)?;
    let entry = format!("160000,{},sdk", "1".repeat(40));
    git(&repo, &["update-index", "--add", "--cacheinfo", &entry])?;
    git(&repo, &["commit", "-qm", "submodule"])?;
    let mut made = manifest(&[&repo])?;
    let wanted = &mut made.repositories[0];
    assert_eq!(wanted.submodules.len(), 1);
    assert_eq!(check(&repo, wanted), Found::Ready { repo: repo.clone() });
    // One that says otherwise isn't opened, whatever was found before.
    wanted.submodules[0].commit = "2".repeat(40);
    let folder = here.0.join("opened");
    let refused = create(&repo, wanted, &folder);
    assert!(refused.as_ref().is_err_and(|e| e.contains("sdk")));
    assert!(!folder.exists());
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
    // As ssh takes it, too.
    let ssh = "git@example.invalid:shop/sdk.git";
    let theirs = here.repo("ssh", ssh)?;
    let key = "url.file:///cache/.insteadOf";
    git(&theirs, &["config", key, "git@example.invalid:"])?;
    assert_eq!(pin(&theirs)?.repository.remotes[0].url, ssh);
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
    // One that puts it on a branch: it is taken off again.
    git(&repo, &["branch", "other"])?;
    write("#!/bin/sh\ngit symbolic-ref HEAD refs/heads/other\n")?;
    let folder = here.0.join("on a branch");
    create(&repo, wanted, &folder)?;
    assert_eq!(git(&folder, &["branch", "--show-current"])?, "");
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
        Found::Ready {
            repo: clone.clone()
        }
    );
    // What it lacks is had from there when it is opened, not when it is looked at.
    let folder = here.0.join("opened");
    assert_eq!(create(&clone, &made.repositories[0], &folder)?, None);
    let content = std::fs::read(folder.join("file.txt")).map_err(text)?;
    assert_eq!(content, b"one");
    // What the manifest says wrongly of a submodule is only seen then.
    let to = here.0.join("another clone");
    let named = to.to_string_lossy().into_owned();
    git(&here.0, &["clone", "-q", "--filter=tree:0", &from, &named])?;
    let mut wrong = made.repositories[0].clone();
    wrong.submodules[0].commit = "0987654321098765432109876543210987654321".into();
    assert!(matches!(check(&to, &wrong), Found::Ready { .. }));
    let refused = create(&to, &wrong, &here.0.join("wrong"));
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("sdk")),
        "{refused:?}"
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
    // Of 255 bytes, the most a file system takes, in fewer characters than are allowed.
    let wide = format!("{}abc", "😀".repeat(63));
    let alike = assemble("Shop", None, [one(&wide), one(&wide)]);
    let names: Vec<usize> = alike.repositories.iter().map(|r| r.name.len()).collect();
    assert!(names.iter().all(|len| *len <= 255), "{names:?}");
    write(&file, &alike)?;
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
