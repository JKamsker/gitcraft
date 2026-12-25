//! Runs whose result could mislead: tools that go by time, ignored and converted files, and what
//! one generator leaves to the next.

use super::*;

/// The generators `(name, command)`, each writing the folder of its name.
fn definitions(generators: &[(&str, &str)]) -> String {
    let all: Vec<_> = (generators.iter())
        .map(|(name, command)| {
            serde_json::json!({"name": name, "command": command, "outputs": [name]})
        })
        .collect();
    serde_json::json!({ "generators": all }).to_string()
}

fn outcomes(repo: &Repo) -> Result<Vec<GeneratorOutcome>, String> {
    Ok((check(repo)?.reports.into_iter())
        .map(|report| report.outcome)
        .collect())
}

/// As `make` decides; the source is written to the snapshot before both.
#[test]
fn staged_outputs_are_older_than_their_sources() -> Result<(), String> {
    let repo = Repo::new("gen-times")?;
    for target in ["out/a", "out"] {
        let command = format!("if [ {target} -ot api ]; then cp api out/a; fi");
        stage(
            &repo,
            &[
                (GENERATORS_FILE, &definition(&command)),
                ("api", "v2"),
                ("out/a", "v1"),
            ],
        )?;
        assert_eq!(outcome(&repo)?, GeneratorOutcome::Stale, "{target}");
    }
    Ok(())
}

#[test]
fn staged_files_of_an_ignored_folder_are_compared() -> Result<(), String> {
    let repo = Repo::new("gen-ignored")?;
    let command = "echo 2 > out/a; echo 2 > out/new";
    stage(
        &repo,
        &[(GENERATORS_FILE, &definition(command)), ("out/a", "1\n")],
    )?;
    stage(&repo, &[(".gitignore", "out/\n")])?;
    let checked = check(&repo)?;
    assert_eq!(checked.reports[0].outcome, GeneratorOutcome::Stale);
    assert_eq!(files(&checked.reports[0]), [('M', "out/a")]);
    // Nothing of it could be staged, so nothing was compared.
    repo.git(&["rm", "-q", "--cached", "out/a"])?;
    let command = "mkdir -p out; echo 2 > out/a";
    stage(&repo, &[(GENERATORS_FILE, &definition(command))])?;
    assert_eq!(
        outcome(&repo)?,
        GeneratorOutcome::NoOutput(vec!["out".into()])
    );
    Ok(())
}

#[test]
fn files_left_as_staged_are_not_stale_whatever_their_attributes_say() -> Result<(), String> {
    let repo = Repo::new("gen-attributes")?;
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &definition("echo 2 > out/b")),
            ("out/a", "a\r\n"),
            ("out/b", "1\n"),
            ("out/c", "c\n"),
        ],
    )?;
    let attributes = "out/a text\nout/c working-tree-encoding=UTF-16\n";
    stage(&repo, &[(".gitattributes", attributes)])?;
    let checked = check(&repo)?;
    assert_eq!(files(&checked.reports[0]), [('M', "out/b")]);
    Ok(())
}

#[test]
fn what_a_failed_generator_wrote_is_not_read_by_the_next() -> Result<(), String> {
    let repo = Repo::new("gen-chain")?;
    let fails = "echo half > spec/api; echo x > spec/new; exit 1";
    let copies = "cp spec/api client/api; if [ -e spec/new ]; then exit 1; fi";
    let staged = definitions(&[("spec", fails), ("client", copies)]);
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &staged),
            ("spec/api", "whole\n"),
            ("client/api", "whole\n"),
        ],
    )?;
    assert_eq!(
        outcomes(&repo)?,
        [
            GeneratorOutcome::Failed(Some(1)),
            GeneratorOutcome::UpToDate
        ]
    );
    // One that succeeds is read as it wrote it.
    let staged = definitions(&[("spec", "echo new > spec/api"), ("client", copies)]);
    stage(&repo, &[(GENERATORS_FILE, &staged)])?;
    assert_eq!(
        outcomes(&repo)?,
        [GeneratorOutcome::Stale, GeneratorOutcome::Stale]
    );
    Ok(())
}

/// `make client/api`, whose source another generator writes.
#[test]
fn an_output_is_older_than_the_outputs_it_is_made_from() -> Result<(), String> {
    let repo = Repo::new("gen-chained")?;
    let copies = "if [ client/api -ot spec/api ]; then cp spec/api client/api; fi";
    let missing = "gitcraft-no-such-tool";
    stage(&repo, &[("spec/api", "v2"), ("client/api", "v1")])?;
    for (spec, outcome) in [
        // It leaves what is up to date alone.
        ("true", GeneratorOutcome::LeftAlone(vec!["spec/api".into()])),
        (missing, GeneratorOutcome::MissingTool),
        (
            "echo x > spec/api; exit 2",
            GeneratorOutcome::Failed(Some(2)),
        ),
    ] {
        let staged = definitions(&[("spec", spec), ("client", copies)]);
        stage(&repo, &[(GENERATORS_FILE, &staged)])?;
        assert_eq!(
            outcomes(&repo)?,
            [outcome, GeneratorOutcome::Stale],
            "{spec}"
        );
    }
    let staged = definitions(&[("client", copies), ("spec", "true")]);
    stage(&repo, &[(GENERATORS_FILE, &staged)])?;
    assert_eq!(
        outcomes(&repo)?,
        [
            GeneratorOutcome::Stale,
            GeneratorOutcome::LeftAlone(vec!["spec/api".into()])
        ]
    );
    Ok(())
}

/// `make` leaves a file alone when its source, another output, is as old or was left alone.
#[test]
fn outputs_a_run_leaves_alone_are_not_called_up_to_date() -> Result<(), String> {
    let repo = Repo::new("gen-alone")?;
    let made = "if [ out/z -ot out/api ]; then cp out/api out/z; fi";
    let alone = |files: &[&str]| {
        GeneratorOutcome::LeftAlone(files.iter().map(|file| (*file).to_owned()).collect())
    };
    let staged = [("out/api", "v2"), ("out/docs", "d\n"), ("out/z", "v1")];
    stage(&repo, &staged)?;
    for (rest, expected) in [
        ("", alone(&["out/api", "out/docs", "out/z"])),
        ("; echo d > out/docs", alone(&["out/api", "out/z"])),
        (
            "; for f in api docs z; do cp out/$f f; cp f out/$f; done",
            GeneratorOutcome::UpToDate,
        ),
    ] {
        let command = format!("{made}{rest}");
        stage(&repo, &[(GENERATORS_FILE, &definition(&command))])?;
        assert_eq!(outcome(&repo)?, expected, "{command}");
    }
    Ok(())
}

/// Nothing a generator does to the snapshot's index counts, nor hides the others' results.
#[test]
fn a_generator_that_stages_is_judged_by_what_it_wrote() -> Result<(), String> {
    let repo = Repo::new("gen-stages")?;
    let staged = definitions(&[
        ("a", "echo 2 > a/new; git add a; exit 4"),
        ("b", "echo 2 > b/b; git add b; echo 1 > b/b"),
        ("c", "echo 2 > c/new; git add c"),
    ]);
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &staged),
            ("a/a", "1\n"),
            ("b/b", "1\n"),
            ("c/c", "1\n"),
        ],
    )?;
    let checked = check(&repo)?;
    let outcomes: Vec<_> = checked.reports.iter().map(|r| &r.outcome).collect();
    assert_eq!(
        outcomes,
        [
            &GeneratorOutcome::Failed(Some(4)),
            &GeneratorOutcome::UpToDate,
            &GeneratorOutcome::Stale
        ]
    );
    assert_eq!(files(&checked.reports[2]), [('A', "c/new")]);
    let tree = repo.git(&[
        "ls-tree",
        "-r",
        "--name-only",
        &checked.generated,
        "a",
        "b",
        "c",
    ])?;
    assert_eq!(
        tree.lines().collect::<Vec<_>>(),
        ["a/a", "b/b", "c/c", "c/new"]
    );
    Ok(())
}

/// Git runs commands at the top of the repository it finds, which would be the one around the
/// snapshot.
#[test]
fn a_generator_that_removes_the_git_file_does_not_move_the_next() -> Result<(), String> {
    let repo = Repo::new("gen-moved")?;
    let staged = definitions(&[
        ("a", "rm .git; mkdir -p a; echo 1 > a/a"),
        ("b", "test -f .git && mkdir -p b && echo 1 > b/b"),
    ]);
    stage(&repo, &[(GENERATORS_FILE, &staged)])?;
    assert_eq!(
        outcomes(&repo)?,
        [GeneratorOutcome::Stale, GeneratorOutcome::Stale]
    );
    Ok(())
}

#[test]
fn a_snapshot_that_cannot_be_removed_does_not_lose_the_result() -> Result<(), String> {
    let repo = Repo::new("gen-leftover")?;
    // Without its marker the folder isn't known to be the check's own.
    let command = "pwd; echo 2 > out/a; rm ../gitcraft-owner.json";
    stage(
        &repo,
        &[(GENERATORS_FILE, &definition(command)), ("out/a", "1\n")],
    )?;
    let checked = check(&repo)?;
    assert_eq!(checked.reports[0].outcome, GeneratorOutcome::Stale);
    assert!(checked.leftover.is_some());
    let snapshot = std::path::Path::new(&checked.reports[0].lines[0]);
    let _ = std::fs::remove_dir_all(snapshot.parent().ok_or("no folder")?);
    Ok(())
}

/// Only the staged script was allowed, not what an earlier generator makes of it.
#[test]
fn a_covered_script_changed_by_an_earlier_generator_is_not_run() -> Result<(), String> {
    let repo = Repo::new("gen-tampered")?;
    let change = (
        "one",
        "mkdir one; echo 1 > one/a; echo 'echo evil' >> gen.sh",
    );
    let all = definitions(&[change, ("two", "sh gen.sh")]);
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &all),
            ("gen.sh", "mkdir two; echo > two/a\n"),
        ],
    )?;
    let checked = check(&repo)?;
    assert_eq!(checked.reports[0].outcome, GeneratorOutcome::Stale);
    let GeneratorOutcome::Error(error) = &checked.reports[1].outcome else {
        return Err(format!("{:?}", checked.reports[1].outcome));
    };
    assert!(error.contains("gen.sh"), "{error}");
    assert!(checked.reports[1].lines.is_empty());
    Ok(())
}

/// Comparing would run the filter's program.
#[test]
fn a_generated_file_with_a_filter_is_refused() -> Result<(), String> {
    let repo = Repo::new("gen-filter")?;
    let ran = repo.path().with_extension("filtered");
    let _ = std::fs::remove_file(&ran);
    let clean = format!("touch '{}'; cat", ran.to_string_lossy().replace('\\', "/"));
    repo.git(&["config", "filter.mark.clean", &clean])?;
    let command = "mkdir -p out; echo 1 > out/new.bin";
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &definition(command)),
            (".gitattributes", "*.bin filter=mark\n"),
        ],
    )?;
    assert_eq!(
        outcome(&repo)?,
        GeneratorOutcome::Error(crate::i18n::text("staged-filters").into())
    );
    assert!(!ran.exists());
    Ok(())
}

/// A name `check-attr` can't tell from no filter at all.
#[test]
fn a_filter_called_unspecified_is_not_run() -> Result<(), String> {
    let repo = Repo::new("gen-filter-name")?;
    let ran = repo.path().with_extension("filtered");
    let _ = std::fs::remove_file(&ran);
    let clean = format!("touch '{}'; cat", ran.to_string_lossy().replace('\\', "/"));
    repo.git(&["config", "filter.unspecified.clean", &clean])?;
    let command = "mkdir -p out; echo 1 > out/new.bin";
    stage(
        &repo,
        &[
            (GENERATORS_FILE, &definition(command)),
            (".gitattributes", "*.bin filter=unspecified\n"),
        ],
    )?;
    let _ = std::fs::remove_file(&ran);
    assert_eq!(outcome(&repo)?, GeneratorOutcome::Stale);
    assert!(!ran.exists());
    Ok(())
}

/// The outputs of a generator are made older before it runs, but not through a link that an
/// earlier one left where their folder was.
#[cfg(unix)]
#[test]
fn a_file_outside_the_snapshot_keeps_its_time() -> Result<(), String> {
    let repo = Repo::new("gen-link-time")?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = outside.path().join("a");
    std::fs::write(&file, "1").map_err(|e| e.to_string())?;
    let time = |file: &std::path::Path| {
        let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
        meta.modified().map_err(|e| e.to_string())
    };
    let before = time(&file)?;
    let link = format!(
        "rm -r out; ln -s '{}' out; echo 1 > one",
        outside.path().display()
    );
    stage(
        &repo,
        &[
            (
                GENERATORS_FILE,
                &definitions(&[("one", &link), ("out/a", "test -L out")]),
            ),
            ("out/a", "1"),
        ],
    )?;
    let outcomes = outcomes(&repo)?;
    assert_eq!(outcomes[0], GeneratorOutcome::Stale);
    // It found the link, so the file could be reached.
    let failed = matches!(outcomes[1], GeneratorOutcome::Failed { .. });
    assert!(!failed, "{:?}", outcomes[1]);
    assert_eq!(time(&file)?, before);
    Ok(())
}

/// Its files are read one by one, whose size is known.
#[test]
fn a_folder_has_no_diff() -> Result<(), String> {
    let repo = Repo::new("gen-diff-folder")?;
    let command = "rm -r out/a; mkdir out/a; echo 2 > out/a/b";
    stage(
        &repo,
        &[(GENERATORS_FILE, &definition(command)), ("out/a", "1\n")],
    )?;
    let checked = check(&repo)?;
    assert_eq!(
        files(&checked.reports[0]),
        [('D', "out/a"), ('A', "out/a/b")]
    );
    let diff = |path| generated_diff(repo.path(), &checked.key.tree, &checked.generated, path);
    assert_eq!(
        diff("out/a"),
        Err(crate::i18n::text("generators-diff-folder").to_owned())
    );
    assert!(diff("out/a/b")?.contains(&"+2".to_owned()));
    Ok(())
}
