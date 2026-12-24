//! Saved results: only for exactly their connection, project and target, within the bounds of
//! age, size and number, and damaged files are no result.
use super::super::findings::{Finding, Metric, Quality, Severity};
use super::super::gate::ServerGate;
use super::*;

const HEAD: &str = "be6c75b85da526349c44e3978374c95e0b80a96d";
const CONNECTION: &str = r#"["Server","https://sonar.example.com",""]"#;

/// A folder of its own per test, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "gitcraft-analysis-cache-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn store(&self) -> Store {
        Store {
            folder: Some(self.0.clone()),
            tokens: Store::tokens(),
        }
    }

    fn files(&self) -> usize {
        fs::read_dir(&self.0).map_or(0, Iterator::count)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn branch(project: &str, name: &str) -> Query {
    Query {
        project: project.into(),
        target: Target::Branch(name.into()),
    }
}

fn analysis(key: &str) -> Analysis {
    Analysis {
        key: Some(key.into()),
        date: Some("2024-01-02T03:04:05+0000".into()),
        revision: Some(HEAD.into()),
    }
}

fn finding(n: usize) -> Finding {
    Finding {
        key: format!("I{n:04}"),
        rule: "rust:S1481".into(),
        message: "Remove this unused \"variable\"\u{a0}…".into(),
        path: Some(format!("src/f{n}.rs")),
        line: u32::try_from(n).ok(),
        severity: Some(Severity::High),
        qualities: [Some(Quality::Security), None, None],
        status: None,
        link: "https://sonar.example.com/x".into(),
    }
}

fn saved(query: Query, findings: usize) -> Saved {
    let read = crate::git::now();
    let report = Report {
        measures: vec![(Metric::NewCoverage, 81.25), (Metric::NewLines, 40.0)],
        findings: (0..findings).map(finding).collect(),
        total: findings,
        consistent: true,
        read,
    };
    let observation = Observation {
        target: query.target.clone(),
        gate: ServerGate::Error,
        analysis: Some(analysis("AX-1")),
        pending: false,
        last_task_failed: false,
        failing: vec!["new_coverage".into()],
        dashboard: "https://sonar.example.com/dashboard?id=p".into(),
    };
    Saved::new(
        CONNECTION.into(),
        query,
        observation,
        read,
        Some(Arc::new(report)),
    )
}

#[test]
fn a_result_comes_back_whole_and_only_for_its_own_connection_project_and_target() {
    let folder = Folder::new("identity");
    let store = folder.store();
    let main = saved(branch("p", "main"), 3);
    assert_eq!(store.load(CONNECTION, &main.query), None, "nothing yet");
    store.save(&main);
    assert_eq!(store.load(CONNECTION, &main.query), Some(main.clone()));
    let pull_request = Query {
        project: "p".into(),
        target: Target::PullRequest("main".into()),
    };
    for other in [branch("p", "Main"), branch("q", "main"), pull_request] {
        assert_eq!(store.load(CONNECTION, &other), None, "{other:?}");
    }
    assert_eq!(store.load("another connection", &main.query), None);
    // A file under the name of another query (a hash collision, a copied file) is not used.
    let other = branch("p", "other");
    let copied = fs::copy(
        folder.0.join(name(CONNECTION, &main.query)),
        folder.0.join(name(CONNECTION, &other)),
    );
    assert!(copied.is_ok());
    assert_eq!(store.load(CONNECTION, &other), None);
    // Without a folder nothing is kept, and nothing fails.
    let nowhere = Store::default();
    nowhere.save(&main);
    assert!(!nowhere.keeps());
    assert_eq!(nowhere.load(CONNECTION, &main.query), None);
}

#[test]
fn findings_are_handed_out_only_for_the_very_analysis_they_are_of() {
    let main = saved(branch("p", "main"), 1);
    assert!(main.report_of(&analysis("AX-1")).is_some());
    let differing = [
        analysis("AX-2"),
        Analysis {
            revision: Some("bfe36592eb7f9f2708b5d358b5b5f33ed535c8cf".into()),
            ..analysis("AX-1")
        },
        Analysis {
            date: Some("2024-01-03T03:04:05+0000".into()),
            ..analysis("AX-1")
        },
        Analysis::default(),
    ];
    for other in &differing {
        assert!(main.report_of(other).is_none(), "{other:?}");
    }
    // An analysis that isn't identified matches nothing, not even itself.
    let mut unknown = main.clone();
    unknown.observation.analysis = Some(Analysis::default());
    assert!(unknown.report_of(&Analysis::default()).is_none());
    // Nor are findings that were inconsistent when they were read.
    let mut inconsistent = main;
    inconsistent.report = Some(Arc::new(Report::default()));
    assert!(inconsistent.report_of(&analysis("AX-1")).is_none());
}

#[test]
fn damaged_oversized_foreign_and_expired_files_are_no_result() -> Result<(), String> {
    let folder = Folder::new("damaged");
    let store = folder.store();
    let main = saved(branch("p", "main"), 2);
    store.save(&main);
    let file = folder.0.join(name(CONNECTION, &main.query));
    let good = fs::read(&file).map_err(|e| e.to_string())?;
    let mut padded = good.clone();
    padded.resize(usize::try_from(MAX_FILE).unwrap_or(0) + 1, b' ');
    for bytes in [Vec::new(), good[..good.len() / 2].to_vec(), padded] {
        fs::write(&file, bytes).map_err(|e| e.to_string())?;
        assert_eq!(store.load(CONNECTION, &main.query), None);
    }
    let keep = i64::try_from(KEEP_FOR.as_secs()).unwrap_or(0);
    let cases = [
        (FORMAT + 1, main.read),
        (FORMAT, main.read - keep - 60),
        // Read in the future: the clock was set back, so its age is unknown.
        (FORMAT, main.read + 3_600),
    ];
    for (format, read) in cases {
        store.save(&Saved {
            format,
            read,
            ..main.clone()
        });
        assert_eq!(store.load(CONNECTION, &main.query), None, "{format} {read}");
    }
    store.save(&main);
    assert!(store.load(CONNECTION, &main.query).is_some());
    // Too large to be read again: not written, and what was there stays.
    let mut huge = main.clone();
    let mut endless = finding(0);
    endless.message = "x".repeat(usize::try_from(MAX_FILE).unwrap_or(0));
    huge.report = Some(Arc::new(Report {
        findings: vec![endless],
        ..Report::default()
    }));
    store.save(&huge);
    assert_eq!(store.load(CONNECTION, &main.query), Some(main));
    Ok(())
}

#[test]
fn the_number_and_age_of_results_are_bounded() -> Result<(), String> {
    let folder = Folder::new("bounds");
    let store = folder.store();
    for n in 0..MAX_FILES + 5 {
        store.save(&saved(branch("p", &format!("b{n}")), 0));
    }
    assert_eq!(folder.files(), MAX_FILES);
    let newest = branch("p", &format!("b{}", MAX_FILES + 4));
    assert!(
        store.load(CONNECTION, &newest).is_some(),
        "the newest stays"
    );
    // A leftover of a crash goes once it is old; another window's may be about to be renamed.
    let temp = folder.0.join(format!("x.json.1-0{TEMP}"));
    fs::write(&temp, b"{").map_err(|e| e.to_string())?;
    let now = SystemTime::now();
    tidy(&folder.0, now);
    assert!(temp.exists());
    tidy(&folder.0, now + STALE_TEMP + Duration::from_secs(60));
    assert!(!temp.exists());
    assert_eq!(folder.files(), MAX_FILES);
    tidy(&folder.0, now + KEEP_FOR + Duration::from_secs(60));
    assert_eq!(folder.files(), 0, "not read again for a month");
    Ok(())
}

#[test]
fn a_query_or_a_whole_project_is_forgotten() {
    let folder = Folder::new("forget");
    let store = folder.store();
    let (main, feature, other) = (
        branch("p", "main"),
        branch("p", "feature/x"),
        branch("q", "main"),
    );
    for query in [&main, &feature, &other] {
        store.save(&saved(query.clone(), 1));
    }
    store.forget(CONNECTION, &main);
    assert!(store.load(CONNECTION, &main).is_none());
    assert!(store.load(CONNECTION, &feature).is_some());
    store.forget_project("another connection", "p");
    assert!(store.load(CONNECTION, &feature).is_some());
    store.forget_project(CONNECTION, "p");
    assert!(store.load(CONNECTION, &feature).is_none());
    assert!(store.load(CONNECTION, &other).is_some());
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_saved_findings() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("private");
    let main = saved(branch("p", "main"), 1);
    folder.store().save(&main);
    let mode = fs::metadata(folder.0.join(name(CONNECTION, &main.query)))
        .map_err(|e| e.to_string())?
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    Ok(())
}
