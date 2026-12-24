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
