//! Generators on real repositories: what the consent covers, that nothing runs without it, and
//! what a run says about the staged files.

use super::definitions::parse;
use super::*;
use crate::git::testlane::fixture::Repo;

/// Copies `schema.txt` to `client/api.txt` through a script of the repository.
const COPY: &str =
    r#"{"generators":[{"name":"client","command":"sh tools/gen.sh","outputs":["client"]}]}"#;

fn write(repo: &Repo, path: &str, text: &str) -> Result<(), String> {
    let file = repo.path().join(path);
    std::fs::create_dir_all(file.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| e.to_string())
}

fn stage(repo: &Repo, files: &[(&str, &str)]) -> Result<(), String> {
    for (path, text) in files {
        write(repo, path, text)?;
        repo.git(&["add", "--", path])?;
    }
    Ok(())
}

/// A repository whose staged client was generated from its staged schema.
fn generated(name: &str) -> Result<Repo, String> {
    let repo = Repo::new(name)?;
    stage(
        &repo,
        &[
            (GENERATORS_FILE, COPY),
            (
                "tools/gen.sh",
                "mkdir -p client\ncp schema.txt client/api.txt\n",
            ),
            ("schema.txt", "v1\n"),
            ("client/api.txt", "v1\n"),
        ],
    )?;
    repo.git(&["commit", "-q", "-m", "base"])?;
    Ok(repo)
}

/// One generator of `command`, writing `out`.
fn definition(command: &str) -> String {
    serde_json::json!({"generators": [{"name": "g", "command": command, "outputs": ["out"]}]})
        .to_string()
}

fn digest(repo: &Repo) -> Result<String, String> {
    Ok(read_generators(repo.path())?.ok_or("none staged")?.digest)
}

fn check(repo: &Repo) -> Result<GeneratorCheck, String> {
    check_generators(repo.path(), &digest(repo)?, &RunStop::default())
}

/// The outcome of the only generator of a check.
fn outcome(repo: &Repo) -> Result<GeneratorOutcome, String> {
    let mut reports = check(repo)?.reports;
    assert_eq!(reports.len(), 1);
    Ok(reports.remove(0).outcome)
}

fn files(report: &GeneratorReport) -> Vec<(char, &str)> {
    (report.files.iter())
        .map(|f| (f.change, f.path.as_str()))
        .collect()
}

#[test]
fn a_staged_schema_shows_its_client_stale_and_changes_nothing() -> Result<(), String> {
    let repo = generated("gen-stale")?;
    assert_eq!(outcome(&repo)?, GeneratorOutcome::UpToDate);
    // Only what is staged counts: an unstaged schema is not what will be committed.
    write(&repo, "schema.txt", "unstaged\n")?;
    assert_eq!(outcome(&repo)?, GeneratorOutcome::UpToDate);
    stage(&repo, &[("schema.txt", "v2\n")])?;
    write(&repo, "client/api.txt", "v2\n")?;
    let index = std::fs::read(repo.path().join(".git/index")).map_err(|e| e.to_string())?;
    let checked = check(&repo)?;
    assert_eq!(checked.reports[0].outcome, GeneratorOutcome::Stale);
    assert_eq!(files(&checked.reports[0]), [('M', "client/api.txt")]);
    let diff = generated_diff(
        repo.path(),
        &checked.key.tree,
        &checked.generated,
        "client/api.txt",
    )?;
    assert!(diff.contains(&"-v1".to_owned()) && diff.contains(&"+v2".to_owned()));
    assert_eq!(
        index,
        std::fs::read(repo.path().join(".git/index")).map_err(|e| e.to_string())?
    );
    assert_eq!(repo.worktree_count()?, 1);
    Ok(())
}

#[test]
fn nothing_runs_without_consent_to_exactly_the_staged_definitions() -> Result<(), String> {
    let repo = generated("gen-consent")?;
    let ran = repo.path().with_extension("ran");
    let _ = std::fs::remove_file(&ran);
    let allowed = digest(&repo)?;
    let marks = format!("touch '{}'\n", ran.to_string_lossy().replace('\\', "/"));
    // A script the definitions name is changed, but they are not.
    stage(&repo, &[("tools/gen.sh", &marks)])?;
    for refused in ["", allowed.as_str()] {
        let refused = check_generators(repo.path(), refused, &RunStop::default());
        assert_eq!(
            refused.err().as_deref(),
            Some(crate::i18n::text("generators-not-allowed"))
        );
        assert!(!ran.exists());
    }
    assert_eq!(repo.worktree_count()?, 1);
    check(&repo)?;
    assert!(ran.exists());
    std::fs::remove_file(&ran).map_err(|e| e.to_string())
}

#[test]
fn the_consent_covers_definitions_and_scripts_but_not_data_or_outputs() -> Result<(), String> {
    let repo = generated("gen-digest")?;
    let first = digest(&repo)?;
    stage(&repo, &[("schema.txt", "v2\n"), ("client/api.txt", "v2\n")])?;
    write(&repo, "tools/gen.sh", "unstaged")?;
    assert_eq!(digest(&repo)?, first);
    let listed = COPY.replace("}]}", r#","scripts":["build"]}]}"#);
    stage(&repo, &[(GENERATORS_FILE, &listed)])?;
    assert!(
        read_generators(repo.path()).is_err(),
        "no such script staged"
    );
    stage(&repo, &[("build/a", "1"), ("build/b", "1")])?;
    let second = read_generators(repo.path())?.ok_or("none")?;
    assert_eq!(second.covered, ["build/a", "build/b", "tools/gen.sh"]);
    assert_ne!(second.digest, first);
    stage(&repo, &[("build/b", "2")])?;
    assert_ne!(digest(&repo)?, second.digest);
    let before = digest(&repo)?;
    repo.git(&["update-index", "--chmod=+x", "build/b"])?;
    assert_ne!(digest(&repo)?, before);
    Ok(())
}

#[test]
fn programs_are_found_however_a_command_names_them() -> Result<(), String> {
    let repo = Repo::new("gen-named")?;
    stage(
        &repo,
        &[
            ("tools/gen.sh", "1"),
            ("tools/run", "1"),
            ("tools/api.yaml", "1"),
            ("out/gen.sh", "1"),
        ],
    )?;
    for command in [
        "sh tools/gen.sh tools/api.yaml",
        "cd tools && ./gen.sh",
        r"sh 'Tools\Gen.sh'",
        "sh tools/../tools/./gen.sh",
        "X=$(sh ../tools/gen.sh)",
    ] {
        stage(&repo, &[(GENERATORS_FILE, &definition(command))])?;
        let covered = read_generators(repo.path())?.ok_or("none")?.covered;
        assert_eq!(covered, ["tools/gen.sh"], "{command}");
    }
    stage(&repo, &[(GENERATORS_FILE, &definition("sh tools/run"))])?;
    let covered = read_generators(repo.path())?.ok_or("none")?.covered;
    assert_eq!(covered, ["tools/run"]);
    Ok(())
}

#[test]
fn consent_is_kept_per_repository_and_can_be_taken_back() {
    let mut allowed = Vec::new();
    allow_generators(&mut allowed, "/a", Some("1"));
    allow_generators(&mut allowed, "/b", Some("1"));
    allow_generators(&mut allowed, "/a", Some("2"));
    assert!(generators_allowed(&allowed, "/a", "2"));
    assert!(!generators_allowed(&allowed, "/a", "1"));
    assert!(generators_allowed(&allowed, "/b", "1"));
    allow_generators(&mut allowed, "/b", None);
    assert!(!generators_allowed(&allowed, "/b", "1"));
    assert_eq!(allowed.len(), 1);
}

#[test]
fn a_missing_or_other_tool_or_a_failure_is_never_called_stale() -> Result<(), String> {
    let repo = Repo::new("gen-tools")?;
    stage(&repo, &[("out/a", "staged")])?;
    let missing = "echo x > out/a; gitcraft-no-such-tool";
    for (command, expected) in [
        (missing, GeneratorOutcome::MissingTool),
        ("echo x > out/a; exit 3", GeneratorOutcome::Failed(Some(3))),
    ] {
        stage(&repo, &[(GENERATORS_FILE, &definition(command))])?;
        assert_eq!(outcome(&repo)?, expected);
    }
    let pinned = |check: &str| {
        serde_json::json!({"generators": [{
            "name": "g", "command": "echo x > out/a", "outputs": ["out"],
            "tool": {"check": check, "version": "5.1"},
        }]})
        .to_string()
    };
    for (tool, expected) in [
        ("gitcraft-no-such-tool", GeneratorOutcome::MissingTool),
        (
            "echo tool 25.1",
            GeneratorOutcome::WrongVersion {
                expected: "5.1".into(),
                found: "tool 25.1".into(),
            },
        ),
        ("echo tool v5.1, built today", GeneratorOutcome::Stale),
    ] {
        stage(&repo, &[(GENERATORS_FILE, &pinned(tool))])?;
        assert_eq!(outcome(&repo)?, expected);
    }
    Ok(())
}

#[test]
fn a_version_is_not_found_inside_another() {
    for line in ["protoc 5.1", "v5.1", "5.1.", "(5.1)", "5.1-beta"] {
        assert!(names_version(line, " 5.1 "), "{line}");
    }
    for line in ["25.1", "5.10", "5.1.2", "1.5.1", "", "5"] {
        assert!(!names_version(line, "5.1"), "{line}");
    }
}

#[test]
fn added_deleted_and_ignored_outputs_are_told_apart() -> Result<(), String> {
    let repo = Repo::new("gen-kinds")?;
    let command = "rm out/gone; echo n > 'out/new ü'; echo c > out/cache.tmp; echo k > out/kept; \
                   echo s > elsewhere";
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &definition(command)),
            (".gitignore", "*.tmp\n"),
            ("out/gone", "g\n"),
            ("out/kept", "k\n"),
        ],
    )?;
    let checked = check(&repo)?;
    assert_eq!(
        files(&checked.reports[0]),
        [('D', "out/gone"), ('A', "out/new ü")]
    );
    // Written outside its outputs: not the generated tree's.
    let tree = repo.git(&["ls-tree", "-r", "--name-only", &checked.generated])?;
    assert!(!tree.contains("elsewhere"), "{tree}");
    Ok(())
}

#[test]
fn outputs_that_exist_nowhere_are_reported() -> Result<(), String> {
    let repo = Repo::new("gen-nowhere")?;
    stage(&repo, &[(GENERATORS_FILE, &definition("true"))])?;
    assert_eq!(
        outcome(&repo)?,
        GeneratorOutcome::NoOutput(vec!["out".into()])
    );
    Ok(())
}

#[test]
fn line_endings_are_compared_as_they_would_be_staged() -> Result<(), String> {
    let repo = Repo::new("gen-crlf")?;
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &definition(r"printf 'a\r\nb\r\n' > out/a")),
            (".gitattributes", "out/* text\n"),
            ("out/a", "a\nb\n"),
        ],
    )?;
    assert_eq!(outcome(&repo)?, GeneratorOutcome::UpToDate);
    Ok(())
}

/// A generator that drops the snapshot's own `.git` must not reach the repository around it.
#[test]
fn a_removed_git_folder_does_not_redirect_the_comparison() -> Result<(), String> {
    let repo = Repo::new("gen-gitfile")?;
    let command = "rm .git; git init -q .; echo x > out/a";
    stage(
        &repo,
        &[(GENERATORS_FILE, &definition(command)), ("out/a", "a")],
    )?;
    let checked = check(&repo)?;
    assert_eq!(files(&checked.reports[0]), [('M', "out/a")]);
    Ok(())
}

#[test]
fn a_stopped_check_runs_nothing() -> Result<(), String> {
    let repo = generated("gen-stopped")?;
    let stop = RunStop::default();
    stop.stop();
    let stopped = check_generators(repo.path(), &digest(&repo)?, &stop);
    assert!(stopped.is_err());
    assert_eq!(repo.worktree_count()?, 1);
    Ok(())
}

#[test]
fn definitions_that_mislead_or_leave_the_repository_are_refused() {
    let with = |name: &str, command: &str, output: &str| {
        serde_json::json!({"generators": [
            {"name": name, "command": command, "outputs": [output]},
        ]})
        .to_string()
    };
    let ok = parse(&with(" g ", "make\n\tgen", "./a//b/"));
    assert!(ok.is_ok_and(|g| g[0].name == "g" && g[0].outputs == ["a/b"]));
    for text in [
        with("", "make", "a"),
        with("g", " ", "a"),
        with("g", "make \u{202e}neg", "a"),
        with("g", "make\u{200b}", "a"),
        with("g", "make\r", "a"),
        with("g", "make", "/etc"),
        with("g", "make", "a/../../b"),
        with("g", "make", "."),
        with("g", "make", "a/.GIT/hooks"),
        with("g", "make", "C:/x"),
        with("g", "make", "a\\b"),
        r#"{"generators":[{"name":"g","command":"make","outputs":[]}]}"#.to_owned(),
        r#"{"generators":[{"name":"g","command":"make","outputs":["a"],"extra":1}]}"#.to_owned(),
        r#"{"generators":[{"name":"g","command":"make","outputs":["a"]},
            {"name":"h","command":"make","outputs":["a/b"]}]}"#
            .to_owned(),
        "[]".to_owned(),
    ] {
        assert!(parse(&text).is_err(), "{text}");
    }
}
