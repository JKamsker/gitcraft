//! Manifests against real repositories, and what is refused in a file.

use std::path::{Path, PathBuf};

use super::*;
use crate::git;

pub(super) struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Result<Self, String> {
        let dir =
            std::env::temp_dir().join(format!("gitcraft manifest ü {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(text)?;
        Ok(Self(dir))
    }

    /// A repository with one commit and `url` as its origin.
    pub fn repo(&self, name: &str, url: &str) -> Result<PathBuf, String> {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).map_err(text)?;
        git(&dir, &["init", "-q", "-b", "main"])?;
        for (key, value) in [
            ("user.name", "T"),
            ("user.email", "t@example.invalid"),
            ("commit.gpgSign", "false"),
            ("core.autocrlf", "false"),
            ("remote.origin.url", url),
        ] {
            git(&dir, &["config", key, value])?;
        }
        commit(&dir, "one")?;
        Ok(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn text(e: std::io::Error) -> String {
    e.to_string()
}

pub(super) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git::run(Some(dir), args).map(|out| out.trim().to_owned())
}

pub(super) fn commit(repo: &Path, content: &str) -> Result<String, String> {
    std::fs::write(repo.join("file.txt"), content).map_err(text)?;
    git(repo, &["add", "file.txt"])?;
    git(repo, &["commit", "-qm", content])?;
    git(repo, &["rev-parse", "HEAD"])
}

pub(super) fn manifest(repos: &[&Path]) -> Result<Manifest, String> {
    let pinned: Result<Vec<_>, _> = repos.iter().map(|r| pin(r)).collect();
    let repositories = pinned?.into_iter().map(|p| p.repository);
    Ok(assemble("Shop", Some(LABELS[0].to_owned()), repositories))
}

#[test]
fn a_workspace_opens_at_its_commits_though_the_branches_moved() -> Result<(), String> {
    let here = Scratch::new("round trip")?;
    let backend = here.repo(
        "backend",
        "https://me:secret@example.invalid/shop/backend.git",
    )?;
    let sdk = here.repo("sdk", "git@example.invalid:shop/sdk.git")?;
    let made = manifest(&[&backend, &sdk])?;
    let file = here.0.join(FILE_NAME);
    write(&file, &made)?;
    let saved = std::fs::read_to_string(&file).map_err(text)?;
    assert!(!saved.contains("secret"), "{saved}");
    let read = read(&file)?;
    assert_eq!(read, made);

    // Someone else's clones: named otherwise, reached otherwise, and further on.
    git(
        &backend,
        &[
            "config",
            "remote.origin.url",
            "ssh://git@example.invalid/shop/backend",
        ],
    )?;
    let moved = commit(&backend, "two")?;
    let unrelated = here.repo("other", "https://example.invalid/shop/other.git")?;
    let known = vec![here.0.join("gone"), unrelated, backend.clone(), sdk.clone()];
    let found = resolve(&read, known);
    let ready = |repo: &PathBuf| Found::Ready { repo: repo.clone() };
    assert_eq!(found, [ready(&backend), ready(&sdk)]);
    for (wanted, repo) in read.repositories.iter().zip([&backend, &sdk]) {
        let folder = here.0.join("opened").join(&wanted.name);
        create(repo, wanted, &folder)?;
        assert_eq!(git(&folder, &["rev-parse", "HEAD"])?, wanted.commit);
        assert_eq!(git(&folder, &["branch", "--show-current"])?, "");
        let file = std::fs::read_to_string(folder.join("file.txt")).map_err(text)?;
        assert_eq!(file, "one");
        // Never over what is there.
        assert!(create(repo, wanted, &folder).is_err());
    }
    assert_eq!(git(&backend, &["rev-parse", "main"])?, moved);
    Ok(())
}

#[test]
fn a_commit_that_is_not_there_is_never_replaced_by_a_branch() -> Result<(), String> {
    let here = Scratch::new("missing")?;
    let url = "https://example.invalid/shop/backend.git";
    let theirs = here.repo("theirs", url)?;
    commit(&theirs, "only theirs")?;
    let made = manifest(&[&theirs])?;
    let wanted = &made.repositories[0];
    let mine = here.repo("mine", url)?;
    // A branch called like the commit isn't the commit.
    let namesake = format!("refs/heads/{}", wanted.commit);
    git(&mine, &["update-ref", &namesake, "HEAD"])?;
    let no_commit = Found::NoCommit { repo: mine.clone() };
    let found = resolve(&made, vec![mine.clone()]);
    assert_eq!(found.first(), Some(&no_commit));
    let folder = here.0.join("opened");
    assert!(create(&mine, wanted, &folder).is_err());
    assert!(!folder.exists());
    // The id of a tag that points at a commit isn't one either.
    git(&mine, &["tag", "-a", "-m", "v1", "v1"])?;
    let mut tag = wanted.clone();
    tag.commit = git(&mine, &["rev-parse", "refs/tags/v1"])?;
    assert_eq!(check(&mine, &tag), no_commit);
    // Another clone that has it is taken instead, wherever it is in the list.
    let found = resolve(&made, vec![mine.clone(), theirs.clone()]);
    assert_eq!(found, [Found::Ready { repo: theirs }]);
    assert_eq!(resolve(&made, Vec::new()), [Found::NoRepository]);
    let plain = here.0.join("plain");
    std::fs::create_dir(&plain).map_err(text)?;
    assert!(matches!(check(&plain, wanted), Found::Failed { .. }));
    let far = PathBuf::from("ssh://nowhere.invalid/backend");
    let why = crate::i18n::text("workspace-manifest-remote").to_owned();
    let refused = Found::Failed {
        repo: far.clone(),
        why,
    };
    assert_eq!(check(&far, wanted), refused);
    assert!(create(&far, wanted, &folder).is_err());
    Ok(())
}

#[test]
fn what_is_not_in_the_commit_is_said() -> Result<(), String> {
    let here = Scratch::new("notes")?;
    let repo = here.repo("backend", "/srv/backend.git")?;
    let head = git(&repo, &["rev-parse", "HEAD"])?;
    let pinned = pin(&repo)?;
    assert_eq!((pinned.uncommitted, pinned.unpublished), (0, true));
    // A folder of this machine is nobody else's.
    assert_eq!(pinned.repository.remotes, []);
    assert_eq!(pinned.repository.branch.as_deref(), Some("main"));
    git(&repo, &["update-ref", "refs/remotes/origin/main", &head])?;
    std::fs::write(repo.join("file.txt"), "edited").map_err(text)?;
    std::fs::write(repo.join("new.txt"), "new").map_err(text)?;
    git(&repo, &["checkout", "-q", "--detach"])?;
    let pinned = pin(&repo)?;
    // Its remote is a folder here, which the manifest doesn't name: nobody else has the commit.
    assert_eq!((pinned.uncommitted, pinned.unpublished), (2, true));
    assert_eq!(pinned.repository.branch, None);

    let empty = here.0.join("empty");
    std::fs::create_dir(&empty).map_err(text)?;
    git(&empty, &["init", "-q"])?;
    assert_eq!(
        pin(&empty),
        Err(crate::i18n::text("workspace-manifest-unborn").to_owned())
    );
    Ok(())
}

#[test]
fn submodules_are_those_the_commit_records() -> Result<(), String> {
    let here = Scratch::new("submodules")?;
    let url = "https://example.invalid/shop/backend.git";
    let repo = here.repo("backend", url)?;
    let hash = "1234567890123456789012345678901234567890";
    let entry = format!("160000,{hash},libs/sdk");
    git(&repo, &["update-index", "--add", "--cacheinfo", &entry])?;
    let modules = "[submodule \"sdk\"]\n\tpath = libs/sdk\n\turl = https://token@example.invalid/shop/sdk.git\n";
    std::fs::write(repo.join(".gitmodules"), modules).map_err(text)?;
    git(&repo, &["add", ".gitmodules"])?;
    git(&repo, &["commit", "-qm", "submodule"])?;
    let mut made = manifest(&[&repo])?;
    assert_eq!(
        made.repositories[0].submodules,
        [Submodule {
            path: "libs/sdk".into(),
            commit: hash.into(),
            url: Some("https://example.invalid/shop/sdk.git".into()),
        }]
    );
    let known = vec![repo.clone()];
    assert_eq!(
        resolve(&made, known.clone()),
        [Found::Ready { repo: repo.clone() }]
    );
    made.repositories[0].submodules[0].commit = "f".repeat(40);
    let path = "libs/sdk".to_owned();
    assert_eq!(
        resolve(&made, known),
        [Found::OtherSubmodule { repo, path }]
    );
    Ok(())
}

#[test]
fn a_file_is_read_only_when_all_of_it_can_be_acted_on() -> Result<(), String> {
    let sha = "a".repeat(40);
    let repository = |name: &str, commit: &str| {
        format!(
            r#"{{"name": {}, "commit": "{commit}"}}"#,
            serde_json::json!(name)
        )
    };
    let whole = |version: u32, repositories: &str| {
        format!(
            r#"{{"format": "gitcraft-workspace", "version": {version}, "name": "Shop", "later": 1, "repositories": [{repositories}]}}"#
        )
    };
    let read = |repositories: &str| file::parse(whole(1, repositories).as_bytes());
    assert!(read(&repository("backend", &sha)).is_ok());
    let marked = format!("\u{feff}{}", whole(1, &repository("backend", &sha)));
    assert!(file::parse(marked.as_bytes()).is_ok());
    for name in [
        "", ".", "..", "a/b", r"a\b", "C:", "nul", "Com1.txt", "x.", "x ", ".git", "-x", "a\nb",
    ] {
        assert!(read(&repository(name, &sha)).is_err(), "{name:?}");
    }
    for commit in ["main", "HEAD", "abcdef1", &sha.to_uppercase(), "--all"] {
        assert!(read(&repository("backend", commit)).is_err(), "{commit}");
    }
    let remotes = r#"{"name": "a\nb", "url": "https://h.example/a"},
        {"name": "x", "url": "/srv/x"}, {"name": "ok", "url": "https://me:pw@h.example/a"}"#;
    let one = format!(r#"{{"name": "a", "commit": "{sha}", "remotes": [{remotes}]}}"#);
    let kept = read(&one)?.repositories.remove(0).remotes;
    let url = "https://h.example/a".to_owned();
    assert_eq!(
        kept,
        [Address {
            name: "ok".into(),
            url
        }]
    );
    let twice = format!("{},{}", repository("SDK", &sha), repository("sdk", &sha));
    assert!(read(&twice).is_err());
    assert!(read("").is_err());
    let newer = file::parse(whole(2, r#""unknown""#).as_bytes()).err();
    assert!(newer.is_some_and(|e| e.contains('2')));
    assert!(file::parse(br#"{"name": "package", "version": "1.0.0"}"#).is_err());
    Ok(())
}

#[test]
fn a_relative_submodule_address_carries_no_secret_and_leads_to_its_place() {
    for (url, given) in [
        ("../sdk.git", Some("../sdk.git")),
        ("./libs/sdk", Some("./libs/sdk")),
        ("../sdk.git?access_token=secret", None),
        ("../sdk.git#secret", None),
        (
            "https://t:secret@example.invalid/sdk",
            Some("https://example.invalid/sdk"),
        ),
    ] {
        assert_eq!(address::submodule(url).as_deref(), given, "{url}");
    }
    for (base, url, whole) in [
        (
            "https://h.invalid/a/b.git",
            "../c.git",
            "https://h.invalid/a/c.git",
        ),
        ("https://h.invalid/a/b/", "./c", "https://h.invalid/a/b/c"),
        ("git@h.invalid:a/b", "../../d/c", "git@h.invalid:d/c"),
        ("git@h.invalid:b", "../c", "git@h.invalid:c"),
        (
            "https://h.invalid/a",
            "ssh://o.invalid/c",
            "ssh://o.invalid/c",
        ),
    ] {
        assert_eq!(address::joined(base, url).as_deref(), Some(whole), "{url}");
    }
}

#[test]
fn addresses_carry_no_secret_and_no_folder() {
    for (url, given) in [
        (
            "https://me:pw@h.example/a/b.git?token=1#x",
            Some("https://h.example/a/b.git"),
        ),
        (
            "https://tok@h.example:8443/a/b",
            Some("https://h.example:8443/a/b"),
        ),
        (
            "ssh://git:pw@h.example:22/a/b",
            Some("ssh://git@h.example:22/a/b"),
        ),
        ("git@h.example:a/b.git", Some("git@h.example:a/b.git")),
        ("/srv/git/b.git", None),
        ("file:///srv/b.git", None),
        (r"C:\git\b", None),
        ("C:/git/b", None),
        ("../b.git", None),
        ("ext::sh -c x", None),
        ("codecommit::eu://b", None),
        ("--upload-pack=x", None),
        // A password that isn't escaped, in a place where it isn't recognized as one.
        ("https://me:p/w@h.example/a/b", None),
        ("https://me:12/34@h.example/a/b", None),
        ("https://me:p#w@h.example/a/b", None),
        ("me:secret@h.example:a/b.git", None),
        (
            "ssh://git@[2001:db8::1]:22/a/b",
            Some("ssh://git@[2001:db8::1]:22/a/b"),
        ),
    ] {
        assert_eq!(address::portable(url).as_deref(), given, "{url}");
    }
    let same = [
        "https://github.com/Owner/Repo.git",
        "git@github.com:owner/repo.git",
        "ssh://git@ssh.github.com:443/owner/repo",
    ]
    .map(address::key);
    assert!(
        same.iter().all(|key| key.is_some() && *key == same[0]),
        "{same:?}"
    );
    assert_ne!(address::key("https://github.com/owner/repo2"), same[0]);
    let azure = [
        "https://me@dev.azure.com/org/project/_git/repo",
        "git@ssh.dev.azure.com:v3/org/project/repo",
    ]
    .map(address::key);
    assert_eq!(azure[0].as_deref(), Some("dev.azure.com/org/project/repo"));
    assert_eq!(azure[0], azure[1]);
    let six = address::key("ssh://git@[2001:db8::1]:22/srv/repo.git");
    assert_eq!(six.as_deref(), Some("[2001:db8::1]/srv/repo"));
    assert_eq!(address::key("git@[2001:db8::1]:/srv/repo.git"), six);
}

#[test]
fn names_of_two_folders_called_alike_are_told_apart() {
    let one = |name: &str| Repository {
        name: name.into(),
        commit: "a".repeat(40),
        branch: None,
        remotes: Vec::new(),
        submodules: Vec::new(),
    };
    let made = assemble("x", None, [one("sdk"), one("SDK"), one("sdk-2"), one("b")]);
    let names: Vec<&str> = made.repositories.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["sdk", "SDK-2", "sdk-2-2", "b"]);
}
