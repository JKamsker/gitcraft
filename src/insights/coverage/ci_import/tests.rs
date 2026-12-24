//! Importing from a recorded forge: which artifact is taken, what its report is taken to be
//! of, and every way there is none.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;

mod parts;

use super::*;
use crate::insights::coverage::{Ask, LineCov, Side, analyze, of_lines};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
/// The repository imported for, where none has to be there.
const HERE: &str = "repo";
const LCOV: &str = "SF:src/lib.rs\nDA:1,3\nDA:2,0\nend_of_record\n";

/// Keeps imports in a folder of its own while it lives.
pub(in crate::insights) struct Kept(
    #[allow(dead_code, reason = "removed with it")] tempfile::TempDir,
);

impl Kept {
    pub fn new() -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        store::ROOT.with(|r| *r.borrow_mut() = Some(dir.path().join("coverage-ci")));
        Ok(Self(dir))
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        store::ROOT.with(|r| *r.borrow_mut() = None);
    }
}

fn zipped(files: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .map_err(|e| e.to_string())?;
        zip.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// A forge that answers from what a test recorded, and notes the archives asked of it.
#[derive(Default)]
struct Recorded {
    runs: Vec<Run>,
    artifacts: HashMap<u64, Vec<Artifact>>,
    archives: HashMap<u64, Vec<u8>>,
    downloaded: RefCell<Vec<u64>>,
}

impl Recorded {
    /// A run started by `event`, with its artifacts: each one's id, name and files.
    fn run(mut self, id: u64, event: &str, files: &[Uploaded<'_>]) -> Result<Self, String> {
        self.runs.push(Run {
            id,
            event: event.into(),
            state: CheckState::Passed,
            ..Run::default()
        });
        for (artifact, name, files) in files {
            self.artifacts.entry(id).or_default().push(Artifact {
                id: *artifact,
                name: (*name).into(),
                run: id,
                ..Artifact::default()
            });
            self.archives.insert(*artifact, zipped(files)?);
        }
        Ok(self)
    }
}

type Uploaded<'a> = (u64, &'a str, &'a [(&'a str, &'a str)]);

impl Builds for Recorded {
    fn runs(&self, _: &Project, _: &str) -> Result<Vec<Run>, String> {
        Ok(self.runs.clone())
    }
    fn artifacts(&self, _: &Project, run: u64) -> Result<Vec<Artifact>, String> {
        Ok(self.artifacts.get(&run).cloned().unwrap_or_default())
    }
    fn archive(&self, _: &Project, artifact: &Artifact) -> Result<Vec<u8>, String> {
        self.downloaded.borrow_mut().push(artifact.id);
        self.archives
            .get(&artifact.id)
            .cloned()
            .ok_or_else(|| "no such artifact".to_owned())
    }
}

fn project(forge: Forge) -> Vec<Project> {
    vec![Project {
        forge,
        host: "example.com".into(),
        path: "owner/repo".into(),
    }]
}

/// Finds the report and keeps it, as an import does.
fn fetch(
    (repo, builds): (&Path, &dyn Builds),
    projects: &[Project],
    of: (&str, &[String]),
    wanted: Option<&str>,
) -> Result<Import, Refused> {
    settle(repo, find(builds, projects, of, wanted)?, None)
}

fn get(builds: &Recorded, wanted: Option<&str>) -> Result<Import, Refused> {
    take(builds, Forge::GitHub, (Path::new(HERE), SHA), wanted)
}

fn kept(sha: &str) -> Result<(Import, std::path::PathBuf), String> {
    store::stored(Path::new(HERE), sha).ok_or_else(|| "not kept".to_owned())
}

fn refused(why: Refusal, artifacts: &[&str]) -> Result<Import, Refused> {
    let artifacts = artifacts.iter().map(|&a| a.to_owned()).collect();
    Err(Refused { why, artifacts })
}

/// The commit `sha` of `repo` has these two files.
fn take(
    builds: &Recorded,
    forge: Forge,
    (repo, sha): (&Path, &str),
    wanted: Option<&str>,
) -> Result<Import, Refused> {
    let files = ["a.py".to_owned(), "src/lib.rs".to_owned()];
    fetch((repo, builds), &project(forge), (sha, &files), wanted)
}

fn of(import: Result<Import, Refused>) -> Result<Import, String> {
    import.map_err(|r| format!("{r:?}"))
}

#[test]
fn a_push_runs_report_is_of_the_commit_it_is_listed_under() -> Result<(), String> {
    let _kept = Kept::new()?;
    let builds = Recorded::default().run(
        7,
        "push",
        &[
            (1, "binaries", &[("app", "x")]),
            (2, "Coverage-report", &[("out/lcov.info", LCOV)]),
        ],
    )?;
    let import = of(get(&builds, None))?;
    assert_eq!((import.run, import.direct), (7, true));
    assert_eq!(import.reports, ["out/lcov.info"]);
    assert_eq!(import.freshness(SHA).evidence, Evidence::Inferred);
    // Only the artifact that looks like coverage was downloaded.
    assert_eq!(*builds.downloaded.borrow(), [2]);
    // Kept, and read back as it was.
    let (stored, source) = kept(SHA)?;
    assert_eq!(stored, import);
    assert_eq!(store::read(&stored, &source)?.files.len(), 1);
    Ok(())
}

#[test]
fn a_sha_that_names_another_commit_shows_the_report_as_stale() -> Result<(), String> {
    let _kept = Kept::new()?;
    let other = "fedcba9876543210fedcba9876543210fedcba98";
    let files: &[_] = &[("lcov.info", LCOV), ("lcov.info.sha", other)];
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", files)])?;
    let import = of(get(&builds, None))?;
    // Its own word wins over the run it is listed under.
    assert_eq!(import.revision(), Some(other));
    assert_eq!(import.freshness(SHA).evidence, Evidence::Unknown);
    let files: &[_] = &[("lcov.info", LCOV), ("lcov.info.sha", SHA)];
    let builds = builds.run(8, "pull_request", &[(2, "coverage", files)])?;
    // A run whose report records this commit is taken before one that records another.
    let import = of(get(&builds, None))?;
    assert_eq!((import.run, import.direct), (8, false));
    assert_eq!(import.freshness(SHA).evidence, Evidence::Observed);
    Ok(())
}

#[test]
fn a_pull_requests_run_says_nothing_without_a_sha() -> Result<(), String> {
    let _kept = Kept::new()?;
    let builds = Recorded::default().run(7, "pull_request", &[(1, "lcov", &[("a.lcov", LCOV)])])?;
    let import = of(get(&builds, None))?;
    assert_eq!(import.revision(), None);
    assert_eq!(import.freshness(SHA).evidence, Evidence::Unknown);
    // GitLab lists a pipeline under the commit it checks out.
    let import = of(take(&builds, Forge::GitLab, (Path::new(HERE), SHA), None))?;
    assert_eq!(import.freshness(SHA).evidence, Evidence::Inferred);
    Ok(())
}

#[test]
fn a_sha_vouches_for_its_own_report_only_and_an_unusable_one_for_none() -> Result<(), String> {
    let _kept = Kept::new()?;
    let other = "fedcba9876543210fedcba9876543210fedcba98";
    let tree = format!("tree {other}\n");
    let long = format!("{SHA}{}", " ".repeat(5000));
    // The `.sha` of each of two reports, and what is known of them after a push and after a
    // pull request.
    let none = Evidence::Unknown;
    let cases = [
        (Some(SHA), Some(SHA), [Evidence::Observed; 2], false),
        (Some(SHA), None, [Evidence::Inferred, none], true),
        (Some(SHA), Some(other), [none; 2], false),
        (Some("main"), Some(other), [none; 2], false),
        (Some(SHA), Some("main"), [none; 2], false),
        (None, Some(""), [none; 2], false),
        (None, Some(tree.as_str()), [none; 2], false),
        (None, Some(long.as_str()), [none; 2], false),
        (
            None,
            Some("\u{feff}0\u{0}1\u{0}2\u{0}3\u{0}4\u{0}5\u{0}6\u{0}7\u{0}"),
            [none; 2],
            false,
        ),
    ];
    for (one, two, evidence, of_merge) in cases {
        let mut files = vec![("a/lcov.info", LCOV), ("b/lcov.info", LCOV)];
        files.extend(one.map(|s| ("a/lcov.info.sha", s)));
        files.extend(two.map(|s| ("b/lcov.info.sha", s)));
        for (event, evidence) in ["push", "pull_request"].into_iter().zip(evidence) {
            let builds = Recorded::default().run(7, event, &[(1, "coverage", &files)])?;
            let import = of(get(&builds, None))?;
            let what = format!("{one:?} {two:?} {event}");
            assert_eq!(import.freshness(SHA).evidence, evidence, "{what}");
            assert_eq!(import.of_merge(), of_merge && event != "push", "{what}");
        }
    }
    Ok(())
}

#[test]
fn a_file_whose_end_fits_another_has_no_coverage_of_it() -> Result<(), String> {
    let _kept = Kept::new()?;
    let lcov = "SF:/home/runner/work/app/app/crates/a/src/lib.rs\nDA:1,3\nend_of_record\n";
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", &[("lcov.info", lcov)])])?;
    let files = ["crates/a/src/lib.rs".to_owned(), "src/lib.rs".to_owned()];
    let builds = (Path::new(HERE), &builds as &dyn Builds);
    of(fetch(builds, &project(Forge::GitHub), (SHA, &files), None))?;
    let (import, source) = kept(SHA)?;
    let report = store::read(&import, &source)?;
    assert!(report.file("crates/a/src/lib.rs", "/x").is_some());
    assert!(report.file("src/lib.rs", "/x").is_none());
    Ok(())
}

#[test]
fn the_configured_artifact_is_the_only_one_taken() -> Result<(), String> {
    let _kept = Kept::new()?;
    let xml = "<coverage><packages><package><classes><class filename=\"a.py\"><lines>\
               <line number=\"1\" hits=\"2\"/></lines></class></classes></package></packages>\
               </coverage>";
    let builds = Recorded::default().run(
        7,
        "push",
        &[
            (1, "coverage", &[("lcov.info", LCOV)]),
            (2, "unit: results.zip", &[("cobertura.xml", xml)]),
        ],
    )?;
    let import = of(get(&builds, Some("unit")))?;
    assert_eq!(import.artifact, "unit: results.zip");
    assert_eq!(import.format(), Format::Cobertura);
    assert_eq!(
        get(&builds, Some("results")),
        refused(Refusal::NoArtifact, &["coverage", "unit: results.zip"])
    );
    Ok(())
}

#[test]
fn every_way_there_is_no_report_is_told_apart() -> Result<(), String> {
    let _kept = Kept::new()?;
    assert_eq!(
        get(&Recorded::default(), None),
        refused(Refusal::NoRuns, &[])
    );
    let mut running = Recorded::default().run(1, "push", &[])?;
    assert_eq!(get(&running, None), refused(Refusal::NoArtifact, &[]));
    running.runs[0].state = CheckState::Running;
    assert_eq!(get(&running, None), refused(Refusal::Running, &[]));

    let upload =
        |files: &[(&str, &str)]| Recorded::default().run(1, "push", &[(1, "coverage", files)]);
    let empty = upload(&[("index.html", "<html>"), ("lcov.info", "not a report")])?;
    assert_eq!(
        get(&empty, None),
        refused(Refusal::NoReport("coverage".into()), &[])
    );

    let mut one = upload(&[("lcov.info", LCOV)])?;
    let artifact = |one: &mut Recorded, change: fn(&mut Artifact)| {
        one.artifacts.values_mut().flatten().for_each(change);
    };
    artifact(&mut one, |a| a.expired = true);
    assert_eq!(
        get(&one, None),
        refused(Refusal::Expired("coverage".into()), &[])
    );
    artifact(&mut one, |a| {
        a.expired = false;
        a.size = Some(MAX_ARCHIVE as u64 + 1);
    });
    assert_eq!(
        get(&one, None),
        refused(Refusal::TooBig("coverage".into()), &[])
    );
    assert!(one.downloaded.borrow().is_empty(), "nothing downloaded");
    // The others are named, to choose from.
    let mut two = one.run(2, "push", &[(9, "binaries", &[("app", "x")])])?;
    assert_eq!(
        get(&two, None),
        refused(Refusal::TooBig("coverage".into()), &["binaries"])
    );
    let mut one = std::mem::take(&mut two);
    one.runs.truncate(1);
    artifact(&mut one, |a| a.size = None);
    one.archives.insert(1, b"not a zip".to_vec());
    let failed = get(&one, None).map_err(|r| r.why);
    assert!(matches!(failed, Err(Refusal::Failed(_))));
    assert_eq!(store::stored(Path::new(HERE), SHA), None, "nothing kept");
    Ok(())
}

#[test]
fn the_reports_of_an_archive_are_read_as_one() -> Result<(), String> {
    let _kept = Kept::new()?;
    let more_still = "SF:src/lib.rs\nDA:1,3\nend_of_record\n";
    let more = "SF:src/lib.rs\nDA:2,1\nend_of_record\n";
    let files: &[_] = &[
        ("a/lcov.info", LCOV),
        ("b/lcov.info", more),
        ("coverage.xml", "<coverage/>"),
        ("../../escape.lcov", more_still),
        ("copy/lcov.info", LCOV),
    ];
    let builds = Recorded::default().run(7, "push", &[(1, "coverage", files)])?;
    let import = of(get(&builds, None))?;
    assert_eq!(import.reports.len(), 3, "{:?}", import.reports);
    let (import, source) = kept(SHA)?;
    // The copy counts nothing twice. Written under names of its own, whatever the archive calls them.
    let folder = source.parent().ok_or("no folder")?;
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    assert_eq!(names, ["0.info", "1.info", "2.info", "source.json"]);
    let report = store::read(&import, &source)?;
    let (file, _) = report.file("src/lib.rs", "/x").ok_or("no file")?;
    assert_eq!(file.lines.get(&1), Some(&6));
    assert_eq!(file.lines.get(&2), Some(&1));
    Ok(())
}

#[test]
fn an_import_speaks_for_its_commit_unless_a_report_here_does() -> Result<(), String> {
    let _kept = Kept::new()?;
    let repo = crate::git::fixture::Repo::new("coverage-ci")?;
    repo.commit("one", &[("src/lib.rs", Some("fn a() {}\n"))])?;
    let sha = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    let side = Side::Commit(sha.clone());
    let read = || of_lines(repo.path(), &side, "src/lib.rs", &[1, 2, 3]);
    assert!(read()?.found.is_none());

    let builds = Recorded::default().run(7, "push", &[(1, "coverage", &[("lcov.info", LCOV)])])?;
    of(take(&builds, Forge::GitHub, (repo.path(), &sha), None))?;
    let covered = [
        (1, LineCov::Covered(3)),
        (2, LineCov::Uncovered),
        (3, LineCov::NotInstrumented),
    ];
    let cov = read()?;
    assert_eq!(cov.lines, covered);
    assert_eq!(cov.found.and_then(|f| f.ci_run), Some(7));
    let all = analyze(repo.path(), &Ask::Commit(sha.clone()), None)?;
    assert_eq!(all.report.and_then(|f| f.ci_run), Some(7));
    // It is of the commit, not of what the working tree holds.
    let here = of_lines(repo.path(), &Side::WorkTree, "src/lib.rs", &[1])?;
    assert!(here.found.is_none());

    let write = |name: &str, text: &str| {
        std::fs::write(repo.path().join(name), text).map_err(|e| e.to_string())
    };
    // A report here of another commit doesn't hide the import; one of this commit is taken.
    write("lcov.info", "SF:src/lib.rs\nDA:1,9\nend_of_record\n")?;
    write("lcov.info.sha", "fedcba9876543210fedcba9876543210fedcba98")?;
    assert_eq!(read()?.found.and_then(|f| f.ci_run), Some(7));
    write("lcov.info.sha", &sha)?;
    let cov = read()?;
    assert_eq!(cov.found.map(|f| f.path).as_deref(), Some("lcov.info"));
    assert_eq!(cov.lines[0], (1, LineCov::Covered(9)));
    Ok(())
}

#[test]
fn the_artifact_is_configured_per_repository() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("coverage-ci-config")?;
    assert_eq!(configured(repo.path())?, None);
    configure(repo.path(), "unit results")?;
    assert_eq!(configured(repo.path())?.as_deref(), Some("unit results"));
    Ok(())
}
