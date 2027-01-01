//! The real diff view, headless, over a repository whose analyzers are fakes written in `sh`
//! and run for real: nothing runs before it is trusted and asked for, then its annotations are
//! marked and listed; a failure, a cancel and a changed file each show as what they are.

use egui_kittest::{Harness, kittest::Queryable};

use super::*;
use crate::analysis::external::config::Runnable;
use crate::analysis::external::{HeadKind, Revisions};
use crate::repo::diff::DiffAct;
use crate::repo::file_view::FileViewAct;
use crate::repo::messages;
use crate::repo::{Action, DiffView};
use crate::settings::Settings;

type Job = Box<dyn FnOnce() -> messages::Msg + Send>;

pub(super) struct Shown {
    pub(super) tab: RepoTab,
    /// Jobs started but not run while `hold` is set.
    pub(super) held: Vec<Job>,
    pub(super) hold: bool,
    pub(super) opened: Vec<(String, Option<String>, usize)>,
    /// How often the view asked for something of the annotations.
    asked: usize,
}

impl Shown {
    /// Runs the jobs `work` starts, and those they start, or holds them.
    pub(super) fn settle(&mut self, ctx: &egui::Context, work: impl FnOnce(&mut RepoTab)) {
        let ((), mut jobs) = messages::record_jobs(|| work(&mut self.tab));
        if self.hold {
            self.held.append(&mut jobs);
            return;
        }
        while !jobs.is_empty() {
            let job = jobs.remove(0);
            let ((), more) = messages::record_jobs(|| self.tab.handle(job(), ctx));
            jobs.extend(more);
        }
    }
}

pub(super) const FAKE: &str = r#"in=$(cat); echo ran >> .git/fake-ran
base=$(printf '%s' "$in" | sed 's/.*"base":"\([^"]*\)".*/\1/')
head=$(printf '%s' "$in" | sed 's/.*"head":"\([^"]*\)".*/\1/')
printf '{"protocol":"gitcraft-analyzer","version":1,"base":"%s","head":"%s",' "$base" "$head"
printf '%s' '"status":"ok","summaries":[{"title":"Two files read"}],"annotations":[
 {"path":"src/lib.rs","line":2,"severity":"error","message":"a bare number"},
 {"path":"src/other.rs","line":7,"severity":"info","message":"elsewhere"}]}'
"#;

/// A repository with a fake analyzer and a broken one, and the diff of its last commit open.
fn harness(name: &str) -> Result<(crate::git::fixture::Repo, Harness<'static, Shown>), String> {
    harness_of(name, |_, two| {
        Ok(DiffKey::Commit {
            hash: two,
            path: "src/lib.rs".into(),
        })
    })
}

/// That repository with the diff open that `key` gives, which may change it first.
pub(super) fn harness_of(
    name: &str,
    key: impl FnOnce(&crate::git::fixture::Repo, String) -> Result<DiffKey, String>,
) -> Result<(crate::git::fixture::Repo, Harness<'static, Shown>), String> {
    let repo = crate::git::fixture::Repo::new(name)?;
    let file = serde_json::json!({ "analyzers": [
        { "name": "fake", "command": FAKE },
        { "name": "broken", "command": "printf 'no config\nin sight\n' >&2; exit 2" },
    ] });
    repo.commit(
        "one",
        &[
            (config::FILE, Some(&file.to_string())),
            ("src/lib.rs", Some("fn a() {}\n")),
        ],
    )?;
    let two = repo.commit("two", &[("src/lib.rs", Some("fn a() {\n    1\n}\n"))])?;
    let key = key(&repo, two)?;
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred(repo.path().to_path_buf(), &ctx);
    let data =
        crate::repo::diff::load(repo.path(), &key, crate::git::DiffOptions::default(), false)?;
    let mut view = DiffView::new(key);
    view.data = Some(Ok(data));
    tab.diff = Some(view);
    let mut styled = false;
    let state = Shown {
        tab,
        held: Vec::new(),
        hold: false,
        opened: Vec::new(),
        asked: 0,
    };
    let h = Harness::builder()
        .with_size([1000.0, 700.0])
        .build_ui_state(
            move |ui, state: &mut Shown| {
                if !styled {
                    crate::theme::install_fonts(ui.ctx());
                    let mut settings = Settings::get(ui.ctx());
                    settings.diff_annotations = true;
                    settings.put_for_test(ui.ctx());
                    styled = true;
                    return;
                }
                let mut acts = Vec::new();
                egui::CentralPanel::default().show(ui, |ui| state.tab.diff_view(ui, &mut acts));
                let ctx = ui.ctx().clone();
                for act in acts {
                    match act {
                        Action::Diff(DiffAct::Annotations(_)) => {
                            state.asked += 1;
                            state.settle(&ctx, |tab| tab.apply(act, &ctx));
                        }
                        Action::FileView(FileViewAct::BlameAt { path, rev, line }) => {
                            state.opened.push((path, rev, line));
                        }
                        _ => {}
                    }
                }
                crate::a11y::end_frame(&ctx);
            },
            state,
        );
    Ok((repo, h))
}

pub(super) fn t(id: &'static str) -> &'static str {
    crate::i18n::text(id)
}

pub(super) fn counted(id: &'static str, count: usize) -> String {
    crate::i18n::message(id, &[("count", count.into())])
}

pub(super) fn error_mark() -> String {
    crate::i18n::message(
        "diff-annotations-mark",
        &[
            ("count", 1usize.into()),
            ("severity", t("diff-annotations-error").into()),
        ],
    )
}

/// The row of the annotation that is of another file.
pub(super) fn elsewhere() -> String {
    crate::i18n::message(
        "diff-annotations-row",
        &[
            ("analyzer", "fake".into()),
            ("severity", t("diff-annotations-info").into()),
            ("place", "src/other.rs:7".into()),
            ("message", "elsewhere".into()),
            ("why", t("diff-annotations-why-other-file").into()),
        ],
    )
}

pub(super) fn shows(h: &Harness<'_, Shown>, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

pub(super) fn click(h: &mut Harness<'_, Shown>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

pub(super) fn trust(h: &mut Harness<'_, Shown>) {
    h.run_steps(4);
    assert!(shows(h, &counted("diff-annotations-untrusted", 2)));
    if !shows(h, FAKE) {
        click(h, t("diff-annotations-review"));
    }
    assert!(shows(h, FAKE), "the command is there to read");
    click(h, t("diff-annotations-trust"));
}

#[test]
fn a_trusted_analyzers_annotations_are_marked_and_listed() -> Result<(), String> {
    let (repo, mut h) = harness("annotations-marked")?;
    let ran = repo.path().join(".git/fake-ran");
    h.run_steps(4);
    assert!(
        !shows(&h, t("diff-annotations-run")),
        "not before it is trusted"
    );
    trust(&mut h);
    assert!(!ran.exists(), "trusting runs nothing");
    // It can be taken back at once.
    click(&mut h, t("diff-annotations-distrust"));
    trust(&mut h);
    // Shown, the view asks for nothing more.
    let asked = h.state().asked;
    h.run_steps(5);
    assert_eq!(h.state().asked, asked);
    click(&mut h, t("diff-annotations-run"));
    assert!(ran.exists());
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);
    // The one that failed says so, and didn't stop the other.
    // In one line, and in full with the summaries.
    let failed = Failure::Exited(Some(2), "no config\nin sight".into()).text();
    let line = failed.lines().next().unwrap_or_default();
    assert!(shows(&h, &format!("broken: {line}")));
    click(&mut h, t("diff-annotations-summaries"));
    assert!(shows(&h, &failed));
    assert!(shows(&h, "Two files read"));
    // What has no line here is listed, and opens its file.
    click(&mut h, &counted("diff-annotations-listed", 1));
    click(&mut h, &elsewhere());
    let opened = h.state().opened.last().cloned().ok_or("not opened")?;
    assert_eq!((opened.0.as_str(), opened.2), ("src/other.rs", 7));

    // The file changes: what it would run now isn't trusted, and nothing of the old is shown.
    let file = repo.path().join(config::FILE);
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    std::fs::write(&file, text.replace("exit 2", "exit 3")).map_err(|e| e.to_string())?;
    let read_again = |h: &mut Harness<'_, Shown>| {
        if let Some(view) = h.state_mut().tab.diff.as_mut() {
            view.data_request += 1;
        }
        h.run_steps(4);
    };
    read_again(&mut h);
    assert!(shows(&h, &counted("diff-annotations-untrusted", 2)));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    assert!(!shows(&h, t("diff-annotations-run-again")));
    // As it was: its results are there again.
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    read_again(&mut h);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);

    // Nothing is known any more of what was read: it is read again.
    h.state_mut().tab.quality_gate = Default::default();
    if let Some(view) = h.state_mut().tab.diff.as_mut() {
        view.annotations.forget();
    }
    h.run_steps(6);
    assert!(shows(&h, t("diff-annotations-run")));
    click(&mut h, t("diff-annotations-run"));
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 1);

    // Off: nothing of it.
    let ctx = h.ctx.clone();
    let toggle = Action::Diff(DiffAct::Annotations(AnnotationsAct::Toggle));
    h.state_mut().tab.apply(toggle, &ctx);
    h.run_steps(3);
    assert!(!Settings::get(&ctx).diff_annotations);
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    assert!(!shows(&h, t("diff-annotations-run-again")));
    Ok(())
}

#[test]
fn another_file_checked_out_since_is_not_run() -> Result<(), String> {
    let (repo, mut h) = harness("annotations-swapped")?;
    trust(&mut h);
    // Nothing told the diff of it.
    let ran = repo.path().join(".git/fake-ran");
    let file = repo.path().join(config::FILE);
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    std::fs::write(&file, text.replace("exit 2", "exit 3")).map_err(|e| e.to_string())?;
    click(&mut h, t("diff-annotations-run"));
    assert!(!ran.exists());
    assert!(shows(&h, &counted("diff-annotations-untrusted", 2)));

    // Neither what waited when it changed, nor what the file that is there now lists.
    std::fs::write(&file, &text).map_err(|e| e.to_string())?;
    h.state_mut().tab.refs.head = "a".repeat(40);
    h.run_steps(4);
    assert!(
        shows(&h, t("diff-annotations-run-again")),
        "read for the new HEAD"
    );
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    click(&mut h, t("diff-annotations-run-again"));
    assert!(!ran.exists());
    assert!(!shows(&h, t("diff-annotations-run-again")));
    Ok(())
}

#[test]
fn two_run_at_once_whatever_they_compare() -> Result<(), String> {
    let (repo, mut h) = harness("annotations-two-runs")?;
    trust(&mut h);
    let ctx = h.ctx.clone();
    let state = h.state_mut();
    state.hold = true;
    let one = crate::git::resolve(repo.path(), "HEAD~1")?;
    state.settle(&ctx, |tab| {
        tab.run_analyzers(&ctx);
        let of = Compared::Commits(Revisions {
            base: None,
            kind: HeadKind::Commit,
            head: one,
        });
        if let Some(view) = tab.diff.as_mut() {
            let ticket = view.annotations.begin(0, "");
            view.annotations.accept(ticket, of);
        }
        tab.run_analyzers(&ctx);
    });
    let running = |state: &Shown| {
        let runs = &state.tab.quality_gate.external.runs;
        let running = |(_, p): &&(Runnable, Progress)| *p == Progress::Running;
        runs.iter()
            .map(|r| r.analyzers.iter().filter(running).count())
            .collect::<Vec<_>>()
    };
    let step = |state: &mut Shown| {
        let answer = state.held.remove(0)();
        state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    };
    // Both read what to ask, then the first's two run.
    step(state);
    step(state);
    assert_eq!(running(state), [2, 0]);
    // As one ends, one of the other starts.
    step(state);
    assert_eq!(running(state), [1, 1]);
    assert!(state.tab.quality_gate.analyzing());
    // One told to stop makes room once it did.
    state.tab.quality_gate.external.runs[0].end(&Failure::Cancelled);
    state.settle(&ctx, |tab| tab.next_analyzers(&ctx));
    assert_eq!(running(state), [0, 1]);
    step(state);
    assert_eq!(running(state), [0, 2]);
    step(state);
    assert!(state.tab.quality_gate.analyzing());
    step(state);
    assert_eq!(running(state), [0, 0]);
    assert!(state.held.is_empty());
    assert!(!state.tab.quality_gate.analyzing());
    Ok(())
}

#[test]
fn a_cancelled_run_says_so_whatever_comes_later() -> Result<(), String> {
    let (repo, mut h) = harness("annotations-cancelled")?;
    trust(&mut h);
    h.state_mut().hold = true;
    click(&mut h, t("diff-annotations-run"));
    assert_eq!(h.state().held.len(), 1, "one job, reading what to ask");
    assert!(!shows(&h, t("diff-annotations-run")), "not twice at once");
    click(&mut h, t("diff-annotations-cancel"));
    let cancelled = format!("fake: {}", Failure::Cancelled.text());
    assert!(shows(&h, &cancelled));
    // The job held comes too late: nothing is started.
    let ctx = h.ctx.clone();
    let state = h.state_mut();
    state.hold = false;
    for job in std::mem::take(&mut state.held) {
        let answer = job();
        state.settle(&ctx, |tab| tab.handle(answer, &ctx));
    }
    h.run_steps(3);
    assert!(shows(&h, &cancelled));
    assert!(!repo.path().join(".git/fake-ran").exists());
    assert_eq!(h.query_all_by_label(&error_mark()).count(), 0);
    Ok(())
}

#[test]
fn a_diff_without_lines_shows_the_analyzers_too() -> Result<(), String> {
    let (_repo, mut h) = harness("annotations-no-lines")?;
    // Its only changes are whitespace, which is ignored.
    if let Some(Some(Ok(data))) = h.state_mut().tab.diff.as_mut().map(|v| v.data.as_mut()) {
        data.lines.clear();
    }
    trust(&mut h);
    click(&mut h, t("diff-annotations-run"));
    assert!(shows(&h, t("diff-annotations-summaries")));
    assert!(shows(&h, &counted("diff-annotations-listed", 2)));
    Ok(())
}

#[test]
fn a_read_that_is_lost_says_so() -> Result<(), String> {
    let (_repo, mut h) = harness("annotations-read-lost")?;
    let ctx = h.ctx.clone();
    let tab = &mut h.state_mut().tab;
    let ((), jobs) = messages::record_rejected_jobs(|| tab.load_diff_annotations(&ctx));
    for job in jobs {
        let answer = job();
        h.state_mut().settle(&ctx, |tab| tab.handle(answer, &ctx));
    }
    let tab = &mut h.state_mut().tab;
    tab.place_diff_annotations(&ctx);
    let status = tab.diff.as_ref().and_then(|v| v.annotations.status());
    assert!(matches!(status, Some(Status::Failed(_))), "{status:?}");
    Ok(())
}

#[test]
fn a_job_that_is_lost_is_a_failure_not_an_empty_result() -> Result<(), String> {
    let (_repo, mut h) = harness("annotations-lost")?;
    trust(&mut h);
    let ctx = h.ctx.clone();
    let tab = &mut h.state_mut().tab;
    let ((), jobs) = messages::record_rejected_jobs(|| tab.run_analyzers(&ctx));
    for job in jobs {
        let answer = job();
        h.state_mut().settle(&ctx, |tab| tab.handle(answer, &ctx));
    }
    h.run_steps(3);
    let run = h.state().tab.quality_gate.external.runs.back();
    let run = run.ok_or("no run")?;
    let lost = |p: &Progress| matches!(p, Progress::Failed(Failure::NotRun(_)));
    assert!(run.analyzers.iter().all(|(_, p)| lost(p)));
    assert!(shows(&h, t("diff-annotations-run-again")));
    Ok(())
}
