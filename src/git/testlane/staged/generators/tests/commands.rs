//! What the consent covers of the files a command names.

use super::*;

const FILES: [&str; 18] = [
    "api.yaml",
    "cmd/gen/main.go",
    "cmd/gen/names.tmpl",
    "cmd/gen/schema.json",
    "cmd/app/app.go",
    "codegen/__main__.py",
    "out/api.ts",
    "out/gen/main.go",
    "out/run.sh",
    "python/make.sh",
    "start.js",
    "tools/api.yaml",
    "tools/build",
    "tools/gen.go",
    "tools/gen.sh",
    "tools/gen.txt",
    "tools/my script.sh",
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
            &[
                "tools/build",
                "tools/gen.go",
                "tools/gen.sh",
                "tools/my script.sh",
            ],
        ),
        ("go run ./cmd/gen", &folder),
        ("cd cmd/gen && go run .", &folder),
        ("python/make.sh", &["python/make.sh"]),
        ("python3.12 python/make.sh", &["python/make.sh"]),
        ("node ./start", &["start.js"]),
        (
            "cd web && npm ci && cd .. && go run ./app",
            &["cmd/app/app.go"],
        ),
        // `gen` could be a script's name too.
        (
            "cd cmd && go run ./gen/",
            &[
                "cmd/gen/main.go",
                "cmd/gen/names.tmpl",
                "tools/gen.go",
                "tools/gen.sh",
            ],
        ),
        ("cd web && python ../codegen", &["codegen/__main__.py"]),
        ("cd web && tsx ../my", &[]),
        ("go run ./out/gen", &["out/gen/main.go"]),
        ("python codegen", &["codegen/__main__.py"]),
        ("python -m codegen", &["codegen/__main__.py"]),
        ("python3 -m tools.gen", &["tools/gen.go", "tools/gen.sh"]),
        ("node tools/gen", &["tools/gen.go", "tools/gen.sh"]),
        ("node -r./tools/gen.go x", &["tools/gen.go"]),
        ("node -rtools/gen.go x", &["tools/gen.go"]),
        ("sh 'tools/my script.sh'", &["tools/my script.sh"]),
        (r"sh tools/my\ script.sh", &["tools/my script.sh"]),
        (r#"sh tools/g""en.sh"#, &["tools/gen.sh"]),
        ("sh -c 'cd tools; sh gen.sh'", &["tools/gen.sh"]),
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
fn folders_a_command_names_are_told_too() -> Result<(), String> {
    let repo = Repo::new("gen-folders")?;
    stage(&repo, &FILES.map(|path| (path, "1")))?;
    for (command, open) in [
        ("x --plugin ./cmd/gen", &["cmd/gen/"][..]),
        ("x -Icmd", &["cmd/"]),
        (r#"for f in tools/*.sh; do sh "$f"; done"#, &["tools/"]),
        ("cat tools/$NAME.sh", &["tools/"]),
        ("cd codegen && npm run it", &["codegen/"]),
        ("node start", &["start.js"]),
        ("python3 .", &["./"]),
        ("go run ./", &["./"]),
        ("go run *.go", &["./"]),
        (r#"for f in ./*.sh; do sh "$f"; done"#, &["./"]),
        ("(cd web && npm ci) && go run .", &["./"]),
        ("cd web && npm ci && cd .. && go run .", &["./"]),
        (
            r#"cd "$(git rev-parse --show-toplevel)" && go run ."#,
            &["./"],
        ),
        ("cd web && npm ci && cd - && go run .", &["./"]),
        ("pushd web && npm ci && popd && go run .", &["./"]),
        ("cd web && go run ..", &["./"]),
        ("cd web/api && go run ../..", &["./"]),
        (
            "cd web && x --plugin ../gen",
            &["cmd/gen/", "out/gen/", "tools/gen.go", "tools/gen.sh"],
        ),
        ("x --plugin ./tools/my\\ script", &["tools/my script.sh"]),
        ("protoc @tools/gen.txt", &["tools/gen.txt"]),
        ("python -mcmd.gen", &["cmd/gen/"]),
        ("make &> out/api.ts", &["out/api.ts"]),
        ("x out/gen", &["out/gen/"]),
        // Where it writes is shown anyway.
        ("x out", &[]),
    ] {
        assert_eq!(
            named(&repo, command)?,
            (vec![], open.iter().map(|o| (*o).to_owned()).collect()),
            "{command}"
        );
    }
    Ok(())
}

/// Definitions are read before anyone allowed them, so none may take long or much memory.
#[test]
fn commands_made_to_be_slow_to_read_are_read_at_once() -> Result<(), String> {
    let repo = Repo::new("gen-hostile")?;
    stage(&repo, &FILES.map(|path| (path, "1")))?;
    let changes: String = (0..1300).map(|n| format!("cd d{n};")).collect();
    let mut quoted = "sh 'a b'".to_owned();
    while quoted.len() < 5_000 {
        quoted = format!(
            "sh -c \"{}\"",
            quoted.replace('\\', "\\\\").replace('"', "\\\"")
        );
    }
    let started = std::time::Instant::now();
    for command in ["a/".repeat(6_000), changes, "a/b/c ".repeat(2_000), quoted] {
        named(&repo, &command)?;
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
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

#[test]
fn the_build_files_of_the_tools_run_are_covered() -> Result<(), String> {
    let repo = Repo::new("gen-builds")?;
    let all = [
        "GNUmakefile",
        "lib/Makefile",
        "package.json",
        "rules.mk",
        "sub/Makefile",
        "sub/package.json",
    ];
    for path in all {
        stage(&repo, &[(path, "x")])?;
    }
    for (command, builds) in [
        ("make gen", &["GNUmakefile", "rules.mk"][..]),
        (
            "make -C sub gen",
            &["GNUmakefile", "rules.mk", "sub/Makefile"],
        ),
        (
            "cd sub && npm run gen",
            &["package.json", "sub/package.json"],
        ),
        ("NPM.cmd run gen", &["package.json"]),
        ("CC=x make gen", &["GNUmakefile", "rules.mk"]),
        ("X=$(date) nice -n 5 make gen", &["GNUmakefile", "rules.mk"]),
        ("protoc api.proto", &[]),
    ] {
        let (covered, _) = named(&repo, command)?;
        assert_eq!(covered, builds, "{command}");
    }
    Ok(())
}

/// Data files, which are covered only when they are run.
#[test]
fn what_runs_after_assignments_and_with_literal_names_is_covered() -> Result<(), String> {
    let repo = Repo::new("gen-shell")?;
    stage(
        &repo,
        &[("gen.txt", "x"), ("$gen.txt", "x"), ("my gen.txt", "x")],
    )?;
    for (command, runs) in [
        ("MODE=dev sh gen.txt", "gen.txt"),
        ("A= B='x y' C=d:e,f sh gen.txt", "gen.txt"),
        ("env A=1 sh gen.txt", "gen.txt"),
        ("X=$(date +%s) sh gen.txt", "gen.txt"),
        ("X=`date` sh gen.txt", "gen.txt"),
        ("sh '$gen.txt'", "$gen.txt"),
        (r#"sh "\$gen.txt""#, "$gen.txt"),
        ("sh -o errexit gen.txt", "gen.txt"),
        ("bash -euo pipefail +o  posix gen.txt", "gen.txt"),
        ("python3 -u -W ignore::Warning gen.txt", "gen.txt"),
        ("bash --rcfile=rc gen.txt", "gen.txt"),
        ("env -u HOME nice -n 5 bash --rcfile rc gen.txt", "gen.txt"),
        (r#"sh "my gen.txt""#, "my gen.txt"),
        (r#"sh -c 'sh "my gen.txt"'"#, "my gen.txt"),
        (r#"sh -c "sh \"my gen.txt\"""#, "my gen.txt"),
        (r"sh -c 'sh my\ gen.txt'", "my gen.txt"),
        (r#"x --run "$(sh 'my gen.txt')""#, "my gen.txt"),
        (r#"sh -c "sh -c 'cd a; . \"my gen.txt\"'""#, "my gen.txt"),
    ] {
        assert_eq!(named(&repo, command)?.0, [runs], "{command}");
    }
    // What comes after the script, or after the code given instead of one, isn't run.
    for command in [
        "X=gen.txt make",
        "sh -e gen.sh gen.txt",
        "python -u -m tool gen.txt",
    ] {
        assert!(named(&repo, command)?.0.is_empty(), "{command}");
    }
    Ok(())
}
