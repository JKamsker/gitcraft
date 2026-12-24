//! The real diff view, headless: a fixture repository's commit, the quality gate's verified
//! findings placed through the overlay's background load and painted as marks, the list of
//! the file's findings without a mark, and a stale label instead of marks once the analysis
//! is not of the commit checked out or of the diff shown.

use std::time::Instant;

use egui_kittest::{Harness, kittest::Queryable};

use super::super::Answer;
use super::super::binding::Binding;
use super::super::tab_tests::connected;
use super::*;
use crate::analysis::Query;
use crate::analysis::Target;
use crate::analysis::findings::{Quality, Report, Severity};
use crate::analysis::gate::{Observation, ServerGate};
use crate::connections::Context;
use crate::repo::diff::DiffAct;
use crate::repo::file_view::FileViewAct;
use crate::repo::{Action, DiffView, messages};
use crate::settings::Settings;

/// The tab, and where the findings it was asked to open are (path, commit, line).
struct State {
    tab: RepoTab,
    opened: Vec<(String, Option<String>, usize)>,
}

fn finding(line: Option<u32>, severity: Severity) -> Finding {
    Finding {
        key: format!("AX-{line:?}"),
        rule: "rust:S1481".into(),
        message: format!("Finding on {line:?}"),
        path: Some("my:project:src/lib.rs".into()),
        line,
        severity: Some(severity),
        qualities: [Some(Quality::Maintainability), None, None],
        status: Some("OPEN".into()),
        link: "https://sonar.example.com/x".into(),
    }
}

/// The gate passed for `head`, with a report of a high finding on the added line 2, a
/// medium one on the whole file and a low one on line 40, which the diff doesn't show.
fn answer(connection: &Context, head: &str) -> Answer {
    let report = Report {
        findings: vec![
            finding(Some(2), Severity::High),
            finding(None, Severity::Medium),
            finding(Some(40), Severity::Low),
        ],
        total: 3,
        consistent: true,
        ..Report::default()
    };
    Answer {
        query: Query {
            project: "my:project".into(),
            target: Target::Branch("main".into()),
        },
        connection: connection.choices.sonar.identity(),
        head: head.into(),
        result: Ok(Observation {
            target: Target::Branch("main".into()),
            gate: ServerGate::Ok,
            analysis: Some(Analysis {
                key: Some("AX".into()),
                date: None,
                revision: Some(head.into()),
            }),
            pending: false,
            last_task_failed: false,
            failing: Vec::new(),
            dashboard: String::new(),
        }),
        report: Some(Ok(report.into())),
        at: Instant::now(),
    }
}

/// The diff view of `src/lib.rs` in `hash` with HEAD at `head`, the gate's answer for `head`
/// and the marks on; each frame's findings load runs at once, its job included.
fn harness(
    repo: &std::path::Path,
    connection: &Context,
    (hash, head): (&str, &str),
) -> Result<Harness<'static, State>, String> {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(repo.to_path_buf(), &ctx);
    tab.refs.current = Some("main".into());
    tab.refs.head = head.into();
    tab.quality_gate.answer = Some(answer(connection, head));
    let key = DiffKey::Commit {
        hash: hash.to_owned(),
        path: "src/lib.rs".into(),
    };
    let data = crate::repo::diff::load(repo, &key, crate::git::DiffOptions::default(), false)?;
    let mut view = DiffView::new(key);
    view.data = Some(Ok(data));
    tab.diff = Some(view);
    let identity = connection.choices.sonar.identity();
    let mut styled = false;
    let state = State {
        tab,
        opened: Vec::new(),
    };
    Ok(Harness::builder().with_size([900.0, 500.0]).build_ui_state(
        move |ui, state: &mut State| {
            if !styled {
                crate::theme::install_fonts(ui.ctx());
                let mut settings = Settings::get(ui.ctx());
                settings.diff_findings = true;
                settings.put_for_test(ui.ctx());
                let binding = Binding {
                    project: "my:project".into(),
                    connection: identity.clone(),
                    ..Binding::default()
                };
                Binding::store(ui.ctx(), &state.tab.path, Some(&binding));
                styled = true;
                return;
            }
            let mut acts = Vec::new();
            egui::CentralPanel::default().show(ui, |ui| state.tab.diff_view(ui, &mut acts));
            let (_, jobs) = messages::record_jobs(|| {
                for act in acts {
                    match act {
                        Action::Diff(DiffAct::Findings(_)) => state.tab.apply(act, ui.ctx()),
                        Action::FileView(FileViewAct::BlameAt { path, rev, line }) => {
                            state.opened.push((path, rev, line));
                        }
                        _ => {}
                    }
                }
            });
            for job in jobs {
                state.tab.handle(job(), ui.ctx());
            }
            crate::a11y::end_frame(ui.ctx());
        },
        state,
    ))
}

fn marks(h: &Harness<'_, State>, severity: Severity) -> usize {
    let name = crate::i18n::message(
        "diff-findings-mark",
        &[
            ("count", 1.into()),
            ("severity", Severity::label(Some(severity)).into()),
        ],
    );
    h.query_all_by_label(&name).count()
}

fn shows(h: &Harness<'_, State>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

#[test]
fn the_diff_marks_findings_of_its_commit_and_lists_the_rest() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("findings-gutter")?;
    let one = repo.commit("one", &[("src/lib.rs", Some("fn a() {}\n"))])?;
    let two = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    let connection = connected();
    let short: String = two.chars().take(8).collect();
    let short_two = short.clone();
    for split in [false, true] {
        let mut h = connection.run(|| harness(repo.path(), &connection, (&two, &two)))?;
        let mut settings = Settings::get(&h.ctx);
        settings.diff_split = split;
        settings.put_for_test(&h.ctx);
        connection.run(|| h.run_steps(4));
        assert_eq!(marks(&h, Severity::High), 1, "split: {split}");
        let current = crate::i18n::message(
            "diff-findings-current",
            &[("sha", short.clone().into()), ("marked", 1.into())],
        );
        assert!(shows(&h, &current), "{current}");
        // The whole-file finding and the one on a line not shown, under a count.
        let listed = crate::i18n::message("diff-findings-listed", &[("count", 2.into())]);
        h.get_by_label(&listed).click();
        connection.run(|| h.run_steps(2));
        let far = crate::i18n::message(
            "diff-findings-row",
            &[
                ("severity", Severity::label(Some(Severity::Low)).into()),
                ("place", "src/lib.rs:40".into()),
                ("message", "Finding on Some(40)".into()),
                ("why", crate::i18n::text("diff-findings-why-outside").into()),
            ],
        );
        assert!(shows(&h, &far), "{far}");
        h.get_by_label(&far).click();
        connection.run(|| h.run_steps(2));
        assert_eq!(
            h.state().opened.last(),
            Some(&("src/lib.rs".to_owned(), Some(two.clone()), 40)),
            "a finding opens its file at its line, at the analyzed commit"
        );
    }

    // HEAD moves: the marks go at once, and the diff says why.
    let mut h = connection.run(|| harness(repo.path(), &connection, (&two, &two)))?;
    connection.run(|| h.run_steps(4));
    assert_eq!(marks(&h, Severity::High), 1);
    h.state_mut().tab.refs.head = one.clone();
    connection.run(|| h.run_steps(3));
    assert_eq!(marks(&h, Severity::High), 0);
    assert!(shows(&h, crate::i18n::text("diff-findings-stale-gate")));

    // The analysis of HEAD (`two`) on the diff of another commit (`one`): no marks.
    let mut h = connection.run(|| harness(repo.path(), &connection, (&one, &two)))?;
    connection.run(|| h.run_steps(4));
    assert_eq!(marks(&h, Severity::High), 0);
    let other = crate::i18n::message("diff-findings-stale-other", &[("sha", short.into())]);
    assert!(shows(&h, &other), "{other}");

    // Off (the palette's toggle): no marks and no banner.
    let mut h = connection.run(|| harness(repo.path(), &connection, (&two, &two)))?;
    connection.run(|| h.run_steps(4));
    let ctx = h.ctx.clone();
    h.state_mut()
        .tab
        .apply(Action::Diff(DiffAct::Findings(FindingsAct::Toggle)), &ctx);
    connection.run(|| h.run_steps(2));
    assert!(!Settings::get(&h.ctx).diff_findings);
    assert_eq!(marks(&h, Severity::High), 0);
    let current = crate::i18n::message(
        "diff-findings-current",
        &[("sha", short_two.into()), ("marked", 1.into())],
    );
    assert!(!shows(&h, &current), "no banner while off");
    // On again: placed afresh.
    h.state_mut()
        .tab
        .apply(Action::Diff(DiffAct::Findings(FindingsAct::Toggle)), &ctx);
    connection.run(|| h.run_steps(4));
    assert_eq!(marks(&h, Severity::High), 1);
    Ok(())
}
