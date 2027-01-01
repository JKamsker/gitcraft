//! Where annotations go, and which runs are kept for which comparison.

use super::runs::KEPT;
use super::*;
use crate::analysis::external::config::File;
use crate::analysis::external::{Annotation, HeadKind, Revisions, Severity, Side};
use crate::repo::diff::annotations::{Note, Shown, Why};
use crate::tasks::Cancellation;

const FILE: &str = r#"{ "analyzers": [
    { "name": "a", "command": "true" }, { "name": "b", "command": "true" } ] }"#;

fn revisions(head: &str) -> Revisions {
    Revisions {
        base: Some("base".into()),
        kind: HeadKind::Commit,
        head: head.into(),
    }
}

fn run_of(head: &str, file: &File) -> Result<Run, String> {
    let trusted = file.trusted(Some(&file.digest)).ok_or("not trusted")?;
    let analyzers = trusted.analyzers().map(|a| (a, Progress::Running));
    Ok(Run {
        number: 1,
        revisions: Some(revisions(head)),
        uncommitted: None,
        digest: file.digest.clone(),
        analyzers: analyzers.collect(),
        prepared: None,
        scope: Scope::default(),
    })
}

fn note(path: &str, side: Side, lines: (u32, u32), severity: Severity) -> Annotation {
    Annotation {
        path: path.into(),
        side,
        line: lines.0,
        end_line: lines.1,
        severity,
        rule: None,
        message: format!("{path}:{}", lines.0),
        link: None,
    }
}

fn done(annotations: Vec<Annotation>) -> Progress {
    Progress::Done(Arc::new(Report {
        annotations,
        ..Report::default()
    }))
}

fn messages(shown: &Shown, notes: &[Note]) -> Vec<String> {
    let notes = notes.iter().filter_map(|&n| shown.note(n));
    notes
        .map(|(name, a)| format!("{name} {}", a.message))
        .collect()
}

#[test]
fn annotations_go_on_the_first_line_shown_of_the_side_they_are_of() -> Result<(), String> {
    use Severity::{Error, Info, Warning};
    let repo = crate::git::fixture::Repo::new("annotations-place")?;
    let long = |edit: &str| {
        let lines: Vec<String> = (1..=40).map(|n| format!("line {n}")).collect();
        lines.join("\n").replace("line 20\n", edit) + "\n"
    };
    repo.commit("one", &[("old.rs", Some(&long("line 20\n")))])?;
    // Line 20 becomes two, and the file is renamed.
    let two = repo.commit(
        "two",
        &[("old.rs", None), ("new.rs", Some(&long("x\ny\n")))],
    )?;
    let key = DiffKey::Commit {
        hash: two.clone(),
        path: "new.rs".into(),
    };
    let data =
        crate::repo::diff::load(repo.path(), &key, crate::git::DiffOptions::default(), false)?;
    let file = File::new(FILE.into());
    let mut run = run_of("head", &file)?;
    let of = changes::resolve(repo.path(), &Comparison::Commit(two))?;
    run.prepared = Some(Arc::new(request::prepare(repo.path(), &of)?));
    run.analyzers[0].1 = done(vec![
        note("new.rs", Side::New, (20, 20), Info),
        note("new.rs", Side::New, (2, 30), Warning),
        note("new.rs", Side::New, (40, 40), Error),
        note("other.rs", Side::New, (20, 20), Error),
        // The old name is another file on the new side, and this one on the old.
        note("old.rs", Side::New, (20, 20), Error),
    ]);
    run.analyzers[1].1 = done(vec![
        note("old.rs", Side::Old, (20, 20), Error),
        note("old.rs", Side::Old, (21, 21), Error),
        note("new.rs", Side::New, (20, 21), Error),
    ]);
    let trusted = file.trusted(Some(&file.digest)).ok_or("not trusted")?;
    let compared = Compared::Commits(revisions("head"));
    let shown = place::shown(&compared, trusted, Some((&run, false)), "new.rs", &data);
    let on = |side, line| {
        let notes = shown.lines.get(&(side, line));
        messages(&shown, notes.map(Vec::as_slice).unwrap_or_default())
    };
    // Most severe first, whoever said it.
    assert_eq!(on(Side::New, 20), ["b new.rs:20", "a new.rs:20"]);
    // The first line shown of a longer range is the context above the change.
    assert_eq!(on(Side::New, 17), ["a new.rs:2"]);
    assert_eq!(on(Side::Old, 20), ["b old.rs:20"]);
    // An unchanged line numbered on the old side is marked where the diff shows it.
    assert_eq!(on(Side::New, 22), ["b old.rs:21"]);
    assert_eq!(shown.marked(), 5);
    let listed: Vec<_> = shown
        .listed
        .iter()
        .map(|&(n, why)| (messages(&shown, &[n]).concat(), why))
        .collect();
    assert_eq!(
        listed,
        [
            ("a new.rs:40".to_owned(), Why::NotShown),
            ("a other.rs:20".to_owned(), Why::OtherFile),
            ("a old.rs:20".to_owned(), Why::OtherFile),
        ]
    );
    // Of a file shown converted, no line shown is one of its own.
    let mut converted = data;
    converted.textconv = Some("tail".into());
    let shown = place::shown(
        &compared,
        trusted,
        Some((&run, false)),
        "new.rs",
        &converted,
    );
    assert_eq!(shown.marked(), 0);
    let own = shown.listed.iter().filter(|(_, w)| *w == Why::Converted);
    assert_eq!((own.count(), shown.listed.len()), (6, 8));
    Ok(())
}

#[test]
fn a_run_is_kept_for_its_commits_and_its_file_only() -> Result<(), String> {
    let file = File::new(FILE.into());
    let mut state = State::default();
    state.add(run_of("one", &file)?);
    assert!(state.run_of(&revisions("one"), &file.digest).is_some());
    assert!(state.run_of(&revisions("two"), &file.digest).is_none());
    assert!(state.run_of(&revisions("one"), "another file").is_none());

    // Run again: the earlier one goes, and is ended.
    let first = state.runs[0].scope.0.clone();
    state.add(run_of("one", &file)?);
    assert_eq!(state.runs.len(), 1);
    assert!(first.is_cancelled());

    // Too many: the oldest that ended goes, not one still running.
    state.runs[0].end(&Failure::Cancelled);
    let mut running: Vec<Cancellation> = Vec::new();
    state.add(run_of("0", &file)?);
    for n in 1..KEPT {
        state.add(run_of(&n.to_string(), &file)?);
        running.push(state.runs[state.runs.len() - 1].scope.0.clone());
    }
    assert_eq!(state.runs.len(), KEPT);
    assert!(state.run_of(&revisions("one"), &file.digest).is_none());
    assert!(!running.iter().any(Cancellation::is_cancelled));
    Ok(())
}

#[test]
fn a_binding_that_is_forgotten_leaves_the_analyzers_alone() -> Result<(), String> {
    let file = File::new(FILE.into());
    let mut gate = super::super::State::default();
    gate.external.add(run_of("one", &file)?);
    gate.reset();
    assert!(gate.analyzing());
    assert!(!gate.external.runs[0].scope.0.is_cancelled());
    Ok(())
}
