//! Packages of real repositories: a Cargo workspace and an npm project, listed by stand-ins for
//! their own tools (answering as the real ones do), with what is left out, what looks shipped by
//! accident, and a published version to compare.

use std::path::{Path, PathBuf};

use super::fake_tools::FakeTool;
use super::*;

const METADATA: [&str; 5] = [
    "metadata",
    "--no-deps",
    "--format-version",
    "1",
    "--offline",
];
const LOCATE: [&str; 3] = ["locate-project", "--message-format", "plain"];
const NPM_PACK: [&str; 4] = ["pack", "--dry-run", "--json", "--ignore-scripts"];

fn list(name: &str) -> [&str; 5] {
    ["package", "--list", "--allow-dirty", "-p", name]
}

fn folder(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("gitcraft package-ü {name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn write(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(file, text);
}

fn git(dir: &Path, args: &[&str]) {
    let out = crate::git::run(Some(dir), args);
    assert!(out.is_ok(), "git {args:?}: {out:?}");
}

fn repo(name: &str) -> PathBuf {
    let dir = folder(name);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.name", "t"]);
    git(&dir, &["config", "user.email", "t@t"]);
    git(&dir, &["config", "commit.gpgSign", "false"]);
    dir
}

/// A workspace: `app` at the top, `tool` in `crates/tool`, `internal` never published.
fn cargo_project() -> PathBuf {
    let dir = repo("cargo");
    write(
        &dir,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/tool\", \"internal\"]\n\n[package]\nname = \"gitcraft-test-app\"\nversion = \"1.2.3\"\nedition = \"2021\"\nlicense = \"MIT\"\nreadme = \"README.md\"\nexclude = [\"src/extra.rs\"]\n",
    );
    write(&dir, "README.md", "# app\n");
    write(&dir, "LICENSE", "MIT\n");
    write(&dir, "src/lib.rs", "pub fn a() {}\n");
    write(&dir, "src/extra.rs", "pub fn b() {}\n");
    write(&dir, ".env", "TOKEN=x\n");
    write(
        &dir,
        "crates/tool/Cargo.toml",
        "[package]\nname = \"gitcraft-test-tool\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"MIT\"\n",
    );
    write(&dir, "crates/tool/src/lib.rs", "\n");
    write(
        &dir,
        "internal/Cargo.toml",
        "[package]\nname = \"internal\"\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = false\n",
    );
    write(&dir, "internal/src/lib.rs", "\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start"]);
    // Left in the folder, not tracked.
    write(&dir, "notes ü.txt", "mine\n");
    dir
}

/// A stand-in `cargo` answering for the workspace at `dir` as cargo does: its top, its
/// packages, and the files each publishable one ships (what `exclude` and the member's `readme`
/// make of them; untracked files in the folder are shipped too).
fn fake_cargo(dir: &Path) -> Result<FakeTool, String> {
    let cargo = FakeTool::install("cargo", dir)?;
    let manifest = |folder: &str| {
        let folder = folder
            .split('/')
            .fold(dir.to_path_buf(), |path, part| path.join(part));
        folder.join("Cargo.toml").display().to_string()
    };
    cargo.answer(&LOCATE, &format!("{}\n", dir.join("Cargo.toml").display()))?;
    let metadata = serde_json::json!({
        "workspace_root": dir.display().to_string(),
        "packages": [
            {"name": "gitcraft-test-tool", "version": "0.1.0", "manifest_path": manifest("crates/tool"), "publish": null},
            {"name": "internal", "version": "0.1.0", "manifest_path": manifest("internal"), "publish": []},
            {"name": "gitcraft-test-app", "version": "1.2.3", "manifest_path": manifest(""), "publish": null},
        ],
    });
    cargo.answer(&METADATA, &metadata.to_string())?;
    cargo.answer(
        &list("gitcraft-test-app"),
        ".cargo_vcs_info.json\n.env\nCargo.lock\nCargo.toml\nCargo.toml.orig\nLICENSE\nREADME.md\nnotes ü.txt\nsrc/lib.rs\n",
    )?;
    cargo.answer(
        &list("gitcraft-test-tool"),
        ".cargo_vcs_info.json\nCargo.lock\nCargo.toml\nCargo.toml.orig\nREADME.md\nsrc/lib.rs\n",
    )?;
    Ok(cargo)
}

#[test]
fn a_cargo_workspace_is_listed_with_what_is_left_out_and_shipped_by_accident() -> Result<(), String>
{
    let dir = cargo_project();
    let cargo = fake_cargo(&dir)?;
    let packages = packages(&dir);
    let app = packages
        .as_ref()
        .ok()
        .and_then(|p| p.iter().find(|p| p.name == "gitcraft-test-app").cloned());
    let report = app.as_ref().map(|p| report(&dir, p));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(packages.is_ok(), "{packages:?}");
    let names: Vec<(String, String)> = packages
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.name, p.dir))
        .collect();
    assert!(names.contains(&("gitcraft-test-app".into(), String::new())));
    assert!(names.contains(&("gitcraft-test-tool".into(), "crates/tool".into())));
    assert!(!names.iter().any(|(n, _)| n == "internal"));
    assert!(matches!(report, Some(Ok(_))), "{report:?}");
    let Some(Ok(report)) = report else {
        return Ok(());
    };
    let shipped: Vec<&str> = report.files.iter().map(|(f, _)| f.as_str()).collect();
    assert!(shipped.contains(&"src/lib.rs"), "{shipped:?}");
    assert!(!shipped.contains(&"src/extra.rs"));
    let missing: Vec<&str> = report.missing.iter().map(|n| n.path.as_str()).collect();
    assert!(missing.contains(&"src/extra.rs"), "{missing:?}");
    let accidental: Vec<&str> = report.accidental.iter().map(|n| n.path.as_str()).collect();
    assert!(accidental.contains(&".env"), "{accidental:?}");
    assert!(accidental.contains(&"notes ü.txt"), "{accidental:?}");
    assert_eq!(report.hint, None);
    // What cargo was asked, in order: the workspace's top and packages, then one listing.
    let app_list = list("gitcraft-test-app").join(" ");
    assert_eq!(
        cargo.calls(),
        [METADATA.join(" "), LOCATE.join(" "), app_list.clone()]
    );
    // The member ships the workspace's README, untracked in its folder and named from outside
    // it: neither left out nor an accident.
    let tool = packages_of(&dir_tool());
    assert!(tool.is_some(), "the tool's report");
    let Some(tool) = tool else { return Ok(()) };
    let shipped: Vec<&str> = tool.files.iter().map(|(f, _)| f.as_str()).collect();
    assert!(shipped.contains(&"README.md"), "{shipped:?}");
    assert!(
        !tool.accidental.iter().any(|n| n.path == "README.md"),
        "{:?}",
        tool.accidental
    );
    assert!(
        !tool.missing.iter().any(|n| n.path.contains("README")),
        "{:?}",
        tool.missing
    );
    assert_eq!(
        cargo.calls()[3..],
        [
            METADATA.join(" "),
            LOCATE.join(" "),
            list("gitcraft-test-tool").join(" ")
        ]
    );
    Ok(())
}

/// A workspace whose member names the workspace's README.
fn dir_tool() -> PathBuf {
    let dir = cargo_project();
    write(
        &dir,
        "crates/tool/Cargo.toml",
        "[package]\nname = \"gitcraft-test-tool\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"MIT\"\nreadme = \"../../README.md\"\n",
    );
    git(&dir, &["commit", "-q", "-am", "readme"]);
    dir
}

/// The report of the workspace member `gitcraft-test-tool` in `dir` (removed after).
fn packages_of(dir: &Path) -> Option<Report> {
    let tool = packages(dir)
        .ok()?
        .into_iter()
        .find(|p| p.name == "gitcraft-test-tool")?;
    let report = report(dir, &tool).ok();
    let _ = std::fs::remove_dir_all(dir);
    report
}

#[test]
fn an_npm_project_is_listed_from_npm_pack() -> Result<(), String> {
    let dir = repo("npm");
    write(
        &dir,
        "package.json",
        "{\n  \"name\": \"gitcraft-test-pkg\",\n  \"version\": \"1.0.0\",\n  \"main\": \"dist/index.js\",\n  \"types\": \"dist/index.d.ts\",\n  \"files\": [\"dist\"]\n}\n",
    );
    write(&dir, "dist/index.js", "module.exports = 1;\n");
    write(&dir, "dist/debug.log", "oops\n");
    write(&dir, "README.md", "# x\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start"]);
    // As npm answers: `files` keeps the README and package.json, and all of `dist`.
    let npm = FakeTool::install("npm", &dir)?;
    let files = [
        ("README.md", 4),
        ("dist/debug.log", 5),
        ("dist/index.js", 20),
        ("package.json", 134),
    ];
    let answer = serde_json::json!([{
        "id": "gitcraft-test-pkg@1.0.0",
        "name": "gitcraft-test-pkg",
        "version": "1.0.0",
        "filename": "gitcraft-test-pkg-1.0.0.tgz",
        "files": files
            .iter()
            .map(|(path, size)| serde_json::json!({"path": path, "size": size, "mode": 420}))
            .collect::<Vec<_>>(),
        "entryCount": files.len(),
        "bundled": [],
    }]);
    npm.answer(&NPM_PACK, &format!("{answer:#}\n"))?;
    let pkg = packages(&dir).ok().and_then(|p| p.into_iter().next());
    let report = pkg.as_ref().map(|p| report(&dir, p));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(npm.calls(), [NPM_PACK.join(" ")]);
    assert!(matches!(report, Some(Ok(_))), "{report:?}");
    let Some(Ok(report)) = report else {
        return Ok(());
    };
    assert!(
        report
            .files
            .contains(&("dist/index.js".to_owned(), Some(20)))
    );
    let shipped: Vec<&str> = report.files.iter().map(|(f, _)| f.as_str()).collect();
    assert!(
        shipped.contains(&"dist/index.js") && shipped.contains(&"package.json"),
        "{shipped:?}"
    );
    let missing: Vec<&str> = report.missing.iter().map(|n| n.path.as_str()).collect();
    assert_eq!(missing, ["dist/index.d.ts"]);
    let accidental: Vec<&str> = report.accidental.iter().map(|n| n.path.as_str()).collect();
    assert_eq!(accidental, ["dist/debug.log"]);
    Ok(())
}

#[test]
fn a_published_archive_is_compared_file_by_file() {
    let bytes = archive::make(
        "gitcraft-test-app-1.2.2",
        &[
            ("Cargo.toml", b"x"),
            ("Cargo.toml.orig", b"x"),
            ("src/lib.rs", b"x"),
            ("src/old.rs", b"x"),
        ],
    );
    let before = archive::list(&bytes).unwrap_or_default();
    let now = vec![
        ("Cargo.toml".to_owned(), None),
        ("src/lib.rs".to_owned(), None),
        ("src/new.rs".to_owned(), None),
    ];
    let (added, gone) = check::compare(Ecosystem::Cargo, &now, &before);
    assert_eq!(added, ["src/new.rs"]);
    assert_eq!(gone, ["src/old.rs"]);
}

#[test]
fn a_repository_without_manifests_says_so() {
    let dir = repo("none");
    write(&dir, "a.txt", "a\n");
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "a"]);
    let found = packages(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(found.is_err_and(|e| e.contains("No Cargo.toml or package.json")));
}
