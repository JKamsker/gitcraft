//! Conformance: fake analyzers, written in `sh`, run for real through the protocol, and
//! answers that break it.

use std::time::{Duration, Instant};

use super::config::{FILE, File, Runnable};
use super::request::{Comparison, Prepared, prepare};
use super::response::read;
use super::run::run;
use super::*;
use crate::git::fixture::Repo;
use crate::tasks::Cancellation;

fn resolve(repo: &std::path::Path, of: &Comparison) -> Result<Revisions, String> {
    super::request::resolve(repo, of)?.ok_or_else(|| "uncommitted".to_owned())
}

/// Reads the request and takes its revisions from it, as an analyzer's first lines.
const ASKED: &str = r#"in=$(cat)
base=$(printf '%s' "$in" | sed 's/.*"base":"\([^"]*\)".*/\1/')
head=$(printf '%s' "$in" | sed 's/.*"head":"\([^"]*\)".*/\1/')
answer() {
  printf '{"protocol":"gitcraft-analyzer","version":1,"base":"%s","head":"%s",%s}' \
    "$base" "$head" "$1"
}
"#;

/// The analyzer `command`, listed in `repo` and trusted.
fn analyzer(repo: &Repo, command: &str, timeout: u64) -> Result<Runnable, String> {
    let text = serde_json::json!({
        "analyzers": [{ "name": "fake", "command": command, "timeout": timeout }]
    });
    let path = repo.path().join(FILE);
    let folder = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    std::fs::write(&path, text.to_string()).map_err(|e| e.to_string())?;
    let file = File::new(text.to_string());
    let trusted = file.trusted(Some(&file.digest)).ok_or("not trusted")?;
    trusted
        .analyzers()
        .next()
        .ok_or_else(|| "no analyzer".to_owned())
}

fn two_commits(name: &str) -> Result<(Repo, Prepared), String> {
    let repo = Repo::new(name)?;
    repo.commit("one", &[("a.rs", Some("1\n2\n3\n")), ("gone", Some("x\n"))])?;
    let two = repo.commit(
        "two",
        &[
            ("a.rs", None),
            ("b b.rs", Some("1\n2\n3\n4\n")),
            ("gone", None),
            ("new", Some("y\n")),
        ],
    )?;
    let prepared = prepare(
        repo.path(),
        &resolve(repo.path(), &Comparison::Commit(two))?,
    )?;
    Ok((repo, prepared))
}

fn answer(repo: &Repo, request: &Prepared, script: &str) -> Result<Report, Failure> {
    let fake = analyzer(repo, &format!("{ASKED}{script}"), 60).map_err(Failure::NotRun)?;
    run(repo.path(), &fake, request, &Cancellation::default())
}

#[test]
fn the_request_names_both_revisions_and_every_file() -> Result<(), String> {
    let (repo, request) = two_commits("analyzer-request")?;
    let json: serde_json::Value =
        serde_json::from_slice(&request.json(repo.path())).map_err(|e| e.to_string())?;
    assert_eq!(json["protocol"], "gitcraft-analyzer");
    assert_eq!(json["version"], 1);
    assert_eq!(json["head"], request.revisions.head.as_str());
    assert_eq!(json["base"].as_str(), request.revisions.base.as_deref());
    assert_eq!(json["head_checked_out"], true);
    assert_eq!(json["head_kind"], "commit");
    let staged = Revisions {
        kind: HeadKind::Staged,
        ..request.revisions.clone()
    };
    let staged = prepare(repo.path(), &staged)?.json(repo.path());
    let staged = String::from_utf8_lossy(&staged).into_owned();
    assert!(staged.contains(r#""head_kind":"staged""#), "{staged}");
    let file = |path: &str, old: Option<&str>, status: &str| serde_json::json!({ "path": path, "old_path": old, "status": status, "binary": false });
    assert_eq!(
        json["files"],
        serde_json::json!([
            file("b b.rs", Some("a.rs"), "renamed"),
            file("gone", None, "deleted"),
            file("new", None, "added"),
        ])
    );
    // A range the other way round, and the root commit.
    let base = request.revisions.base.clone().ok_or("no base")?;
    assert_eq!(
        request.renamed.get("b b.rs").map(String::as_str),
        Some("a.rs")
    );
    let back = Comparison::Range {
        from: request.revisions.head.clone(),
        to: base.clone(),
    };
    let back = prepare(repo.path(), &resolve(repo.path(), &back)?)?;
    assert_eq!(back.revisions.head, base);
    let text = String::from_utf8_lossy(&back.json(repo.path())).into_owned();
    assert!(text.contains("\"head_checked_out\":false"), "{text}");
    let root = prepare(
        repo.path(),
        &resolve(repo.path(), &Comparison::Commit(base))?,
    )?;
    assert_eq!(root.revisions.base, None);
    assert!(String::from_utf8_lossy(&root.json(repo.path())).contains("\"base\":null"));
    // Asked again after another commit is checked out, it says so.
    repo.commit("three", &[("new", Some("z\n"))])?;
    let text = String::from_utf8_lossy(&request.json(repo.path())).into_owned();
    assert!(text.contains("\"head_checked_out\":false"), "{text}");
    Ok(())
}

#[test]
fn a_conforming_analyzers_report_is_read_in_a_fixed_order() -> Result<(), String> {
    let (repo, request) = two_commits("analyzer-ok")?;
    // Run at the top of the repository, with git at hand, and an unknown field ignored.
    let script = r#"
lines=$(git show "$head:b b.rs" | wc -l | tr -d ' ')
[ -f new ] || exit 9
echo "progress goes here" >&2
answer '"status":"ok","later":1,"tool":{"name":"fake","version":"2.0"},
 "summaries":[{"title":"Lines","text":"'"$lines"'\n\tof them"}],
 "annotations":[
  {"path":"b b.rs","line":4,"severity":"info","message":"last"},
  {"path":"b b.rs","line":1,"end_line":2,"severity":"error","rule":"R1","message":"first",
   "link":"https://example.com/R1"},
  {"path":"b b.rs","line":4,"severity":"info","message":"last"},
  {"path":"a.rs","side":"old","line":3,"severity":"warning","message":"was \u001b[31mhere"}]'
"#;
    let report = answer(&repo, &request, script).map_err(|f| f.text())?;
    assert_eq!(report.tool.as_deref(), Some("fake 2.0"));
    assert_eq!(report.summaries[0].title, "Lines");
    assert_eq!(report.summaries[0].text, "4\n of them");
    let at: Vec<_> = report
        .annotations
        .iter()
        .map(|a| {
            (
                a.path.as_str(),
                a.side,
                a.line,
                a.end_line,
                a.message.as_str(),
            )
        })
        .collect();
    assert_eq!(
        at,
        [
            ("a.rs", Side::Old, 3, 3, "was [31mhere"),
            ("b b.rs", Side::New, 1, 2, "first"),
            ("b b.rs", Side::New, 4, 4, "last"),
        ]
    );
    assert_eq!(report.annotations[1].rule.as_deref(), Some("R1"));
    Ok(())
}

#[test]
fn what_an_analyzer_says_it_cannot_do_is_no_report() -> Result<(), String> {
    let (repo, request) = two_commits("analyzer-status")?;
    assert_eq!(
        answer(
            &repo,
            &request,
            r#"answer '"status":"unsupported","message":"no Rust"'"#
        ),
        Err(Failure::Unsupported("no Rust".into()))
    );
    assert_eq!(
        answer(
            &repo,
            &request,
            r#"answer '"status":"error","message":"no config"'"#
        ),
        Err(Failure::Error("no config".into()))
    );
    // A failed exit is a failure, whatever was answered before it.
    let failed = answer(
        &repo,
        &request,
        "answer '\"status\":\"ok\"'\necho 'went wrong' >&2\nexit 3",
    );
    assert_eq!(failed, Err(Failure::Exited(Some(3), "went wrong".into())));
    // One that never reads its input is as good as any other.
    let deaf = analyzer(&repo, "exit 4", 60)?;
    let deaf = run(repo.path(), &deaf, &request, &Cancellation::default());
    assert_eq!(deaf, Err(Failure::Exited(Some(4), String::new())));
    // Nothing runs once the file lists something else.
    let trusted = analyzer(&repo, "touch ran", 60)?;
    analyzer(&repo, "touch ran; true", 60)?;
    let ran = run(repo.path(), &trusted, &request, &Cancellation::default());
    assert_eq!(ran, Err(Failure::Changed));
    assert!(!repo.path().join("ran").exists());
    Ok(())
}

#[test]
fn an_analyzer_is_stopped_at_its_timeout_and_when_cancelled() -> Result<(), String> {
    let (repo, request) = two_commits("analyzer-stop")?;
    // Bounded all the same, should stopping it fail.
    // What writes is a process the analyzer started, which outlives it unless it is stopped too.
    let slow = "(echo > started; sleep 3; echo late > late.txt) & wait";
    let began = Instant::now();
    let ran = run(
        repo.path(),
        &analyzer(&repo, slow, 1)?,
        &request,
        &Cancellation::default(),
    );
    assert_eq!(ran, Err(Failure::TimedOut(1)));
    std::fs::remove_file(repo.path().join("started")).map_err(|e| e.to_string())?;

    let cancel = Cancellation::default();
    let slow = analyzer(&repo, slow, 60)?;
    let ran = std::thread::scope(|s| {
        let running = s.spawn(|| run(repo.path(), &slow, &request, &cancel));
        let started = repo.path().join("started");
        while !started.exists() && !running.is_finished() && began.elapsed().as_secs() < 60 {
            std::thread::sleep(Duration::from_millis(20));
        }
        cancel.cancel();
        running.join().map_err(|_| "panicked".to_owned())
    })?;
    assert_eq!(ran, Err(Failure::Cancelled));
    // What they had started would have written by now.
    std::thread::sleep(Duration::from_secs(4));
    assert!(!repo.path().join("late.txt").exists());
    Ok(())
}

#[test]
fn an_answer_that_breaks_the_protocol_is_refused_whole() {
    let revisions = Revisions {
        kind: HeadKind::Commit,
        base: None,
        head: "abc".into(),
    };
    let whole = |rest: &str| {
        format!(r#"{{"protocol":"gitcraft-analyzer","version":1,"base":null,"head":"abc"{rest}}}"#)
    };
    assert_eq!(
        read(whole(r#","status":"ok""#).as_bytes(), &revisions),
        Ok(Report::default()),
        "found nothing"
    );
    let one = |fields: &str| {
        let good = r#"{"path":"a","line":1,"severity":"info","message":"m"}"#;
        whole(&format!(
            r#","status":"ok","annotations":[{good},{{{fields}}}]"#
        ))
    };
    let of = |head: &str| whole(r#","status":"ok""#).replace(r#""head":"abc""#, head);
    let many = vec![r#"{"title":"t"}"#; 21].join(",");
    for (out, why) in [
        (String::new(), "nothing was written"),
        ("done".to_owned(), "expected"),
        (whole(r#","status":"ok""#) + "{}", "trailing"),
        (whole(r#","status":"fine""#), "fine"),
        (whole(""), "status"),
        (
            whole(r#","status":"ok""#).replace("gitcraft-", "x"),
            "protocol",
        ),
        // Another version, whatever else it says.
        (
            r#"{"protocol":"gitcraft-analyzer","version":2,"new":[]}"#.to_owned(),
            "version is 2",
        ),
        (of(r#""head":"def""#), "revisions"),
        (
            of(r#""head":"abc","x":0"#).replace(r#""base":null,"#, ""),
            "base",
        ),
        (
            of(r#""head":"abc""#).replace("null", r#""abc""#),
            "revisions",
        ),
        (
            one(r#""path":"../b","line":1,"severity":"info","message":"m""#),
            "annotations[1]: path",
        ),
        (
            one(r#""path":"/etc/x","line":1,"severity":"info","message":"m""#),
            "path",
        ),
        (
            one(r#""path":"b","line":0,"severity":"info","message":"m""#),
            "line",
        ),
        (
            one(r#""path":"b","line":3,"end_line":2,"severity":"info","message":"m""#),
            "line",
        ),
        (
            one(r#""path":"b","line":-1,"severity":"info","message":"m""#),
            "-1",
        ),
        (
            one(r#""path":"b","line":1,"severity":"fatal","message":"m""#),
            "fatal",
        ),
        (
            one(r#""path":"b","line":1,"severity":"info","message":" \u202e""#),
            "message",
        ),
        (
            one(r#""path":"b","line":1,"severity":"info","message":"m","link":"file:///etc""#),
            "link",
        ),
        (
            whole(&format!(r#","status":"ok","summaries":[{many}]"#)),
            "20 summaries",
        ),
    ] {
        let said = read(out.as_bytes(), &revisions);
        assert!(
            matches!(&said, Err(Failure::Malformed(said)) if said.contains(why)),
            "{out}\n{said:?}"
        );
    }
}

#[test]
fn only_the_exact_text_trusted_may_run() -> Result<(), String> {
    let text = r#"{ "analyzers": [ { "name": "a", "command": "true" } ] }"#;
    let file = File::new(text.into());
    assert_eq!(file.analyzers.as_ref().map(|a| a[0].timeout), Ok(60));
    assert!(file.trusted(None).is_none());
    assert!(file.trusted(Some(&file.digest)).is_some());
    let changed = File::new(text.replace("true", "true ").to_owned());
    assert!(changed.trusted(Some(&file.digest)).is_none());

    let one = r#"{"name":"a","command":"true"}"#;
    for bad in [
        "{}".to_owned(),
        r#"{"analyzers":[]}"#.to_owned(),
        format!(r#"{{"analyzers":[{one},{one}]}}"#),
        format!(r#"{{"analyzers":[{}]}}"#, vec![one; 17].join(",")),
        r#"{"analyzers":[{"name":" ","command":"x"}]}"#.to_owned(),
        r#"{"analyzers":[{"name":"a","command":" "}]}"#.to_owned(),
        r#"{"analyzers":[{"name":"a","command":"x \u202e y"}]}"#.to_owned(),
        // Drawn as nothing, or as a space.
        r#"{"analyzers":[{"name":"a","command":"x\u206ay"}]}"#.to_owned(),
        r#"{"analyzers":[{"name":"a","command":"x\u00a0y"}]}"#.to_owned(),
        r#"{"analyzers":[{"name":"a","command":"x","timeout":0}]}"#.to_owned(),
        r#"{"analyzers":[{"name":"a","command":"x","timeout":601}]}"#.to_owned(),
        // A field gitcraft doesn't know may be a condition it would be wrong to pass over.
        r#"{"analyzers":[{"name":"a","command":"x","only":"main"}]}"#.to_owned(),
    ] {
        let file = File::new(bad.clone());
        assert!(file.analyzers.is_err(), "{bad}");
        assert!(file.trusted(Some(&file.digest)).is_none(), "{bad}");
    }

    // What it repeats of the file is a line at most.
    let long = File::new(format!(r#"{{"{}\n":1}}"#, "x\\n".repeat(20_000)));
    let said = long.analyzers.err().ok_or("taken")?;
    assert!(
        said.lines().count() == 1 && said.chars().count() < 400,
        "{said}"
    );

    let repo = Repo::new("analyzer-file")?;
    assert_eq!(super::config::read(repo.path())?, None);
    repo.commit("one", &[(FILE, Some(text))])?;
    assert_eq!(super::config::read(repo.path())?, Some(file));
    Ok(())
}
