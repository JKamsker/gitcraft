//! What the consent covers of the files a command names.

use super::*;

const FILES: [&str; 12] = [
    "api.yaml",
    "cmd/gen/main.go",
    "cmd/gen/names.tmpl",
    "cmd/gen/schema.json",
    "out/api.ts",
    "out/run.sh",
    "tools/api.yaml",
    "tools/build",
    "tools/gen.go",
    "tools/gen.sh",
    "tools/gen.txt",
    "unrelated.sh",
];

/// `(covered, only named)` of one generator of `command` writing `out`.
fn named(repo: &Repo, command: &str) -> Result<(Vec<String>, Vec<String>), String> {
    stage(repo, &[(GENERATORS_FILE, &definition(command))])?;
    let read = read_generators(repo.path())?.ok_or("none")?;
    Ok((read.covered, read.open))
}

#[test]
fn what_a_command_runs_is_covered_however_it_is_named() -> Result<(), String> {
    let repo = Repo::new("gen-named")?;
    stage(&repo, &FILES.map(|path| (path, "1")))?;
    let folder = ["cmd/gen/main.go", "cmd/gen/names.tmpl"];
    for (command, covered) in [
        ("sh tools/gen.sh", &["tools/gen.sh"][..]),
        (r"sh 'Tools\Gen.sh'", &["tools/gen.sh"]),
        ("sh tools/../tools/./gen.sh", &["tools/gen.sh"]),
        ("X=$(sh ../tools/gen.sh)", &["tools/gen.sh"]),
        ("sh $PWD/tools/gen.sh", &["tools/gen.sh"]),
        ("D=tools; sh $D/gen.go", &["tools/gen.go"]),
        ("sh /home/me/repo/tools/gen.sh", &["tools/gen.sh"]),
        ("sh tools/build", &["tools/build"]),
        ("go run tools/gen.go", &["tools/gen.go"]),
        // Data, or an output, that is run.
        ("sh -e tools/gen.txt", &["tools/gen.txt"]),
        ("true && . tools/gen.txt", &["tools/gen.txt"]),
        ("python3 out/run.sh", &["out/run.sh"]),
        ("out/run.sh", &["out/run.sh"]),
        (
            "sh tools/*.sh",
            &["tools/build", "tools/gen.go", "tools/gen.sh"],
        ),
        ("go run ./cmd/gen", &folder),
        ("make unrelated", &[]),
    ] {
        assert_eq!(named(&repo, command)?.0, covered, "{command}");
    }
    Ok(())
}

#[test]
fn data_and_outputs_a_command_names_are_told_but_not_covered() -> Result<(), String> {
    let repo = Repo::new("gen-open")?;
    stage(&repo, &FILES.map(|path| (path, "1")))?;
    let command = "npx openapi-typescript ./api.yaml --output=out/api.ts";
    let (covered, open) = named(&repo, command)?;
    assert_eq!(covered, Vec::<String>::new());
    // The command could have changed to `tools` first.
    assert_eq!(open, ["api.yaml", "out/api.ts", "tools/api.yaml"]);
    let before = digest(&repo)?;
    stage(&repo, &[("api.yaml", "2"), ("out/api.ts", "2")])?;
    assert_eq!(digest(&repo)?, before);
    repo.git(&["update-index", "--chmod=+x", "api.yaml"])?;
    assert_eq!(named(&repo, command)?.0, ["api.yaml"]);
    Ok(())
}

#[test]
fn outputs_beneath_a_staged_file_are_refused() -> Result<(), String> {
    let repo = Repo::new("gen-below")?;
    let below = definition("true").replace(r#"["out"]"#, r#"["out/a/b"]"#);
    stage(&repo, &[("out/a", "1"), (GENERATORS_FILE, &below)])?;
    assert!(read_generators(repo.path()).is_err());
    Ok(())
}
