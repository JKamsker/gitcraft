//! Pinned commit ranges, on real repositories: a pin stays on the commits it was saved with.

use super::ranges::{self, Range, State};
use super::store::{self, Task};
use super::tab_tests::{act, opened};
use super::{TaskAct, refname};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

fn range(spec: &str) -> Result<Range, String> {
    Range::typed(spec).ok_or_else(|| format!("{spec} not taken"))
}

/// The states read for the window's context.
fn states(tab: &RepoTab) -> Vec<(String, State)> {
    let window = tab.task_context.window.as_ref();
    match window.and_then(|w| w.read.as_ref()) {
        Some(Ok(read)) => (read.fresh.iter().flat_map(|f| &f.ranges))
            .map(|(range, state)| (range.spec.clone(), state.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn only_two_names_with_two_dots_are_a_range() {
    for (typed, taken) in [
        ("main..topic", true),
        ("  v1.2..HEAD~3 ", true),
        ("origin/main..feature/x.y", true),
        ("main...topic", false),
        ("main..", false),
        ("..topic", false),
        ("main", false),
        ("--output=x..main", false),
        ("main..--all", false),
        ("a b..c", false),
        ("a..b..c", false),
        ("^main..topic", false),
        ("", false),
    ] {
        assert_eq!(Range::typed(typed).is_some(), taken, "{typed:?}");
    }
    let same = [Range::typed("a..b"), Range::typed("a..b")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    assert_eq!(ranges::tidy(&same).len(), 1);
}

/// Saved through the window: the pin takes the commits its names meant then, keeps them when
/// the branch is rewritten, and says so.
#[test]
fn a_pinned_range_stays_on_its_commits_when_the_branch_is_rewritten() -> Result<(), String> {
    let repo = TestRepo::new("task ranges")?;
    repo.branch("topic", "main")?;
    repo.commit("a.txt", "a\n", "a")?;
    repo.commit("b.txt", "b\n", "b")?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.ranges = vec![range("main..topic")?];
    act(&mut tab, TaskAct::Save, &ctx)?;

    let kept = |tab: &RepoTab| -> Result<Vec<Range>, String> {
        let window = tab.task_context.window.as_ref().ok_or("closed")?;
        Ok(window.draft.ranges.clone())
    };
    let pinned = kept(&tab)?;
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].from, repo.tip("main")?);
    assert_eq!(pinned[0].to, repo.tip("topic")?);
    let commits = |count, left| [("main..topic".to_owned(), State::Commits { count, left })];
    assert_eq!(states(&tab), commits(2, false));

    // Rewritten: the pin still names the two commits, and says the branch left them.
    repo.git(&["reset", "-q", "--hard", "main"])?;
    repo.commit("c.txt", "c\n", "c")?;
    act(&mut tab, TaskAct::Refresh, &ctx)?;
    assert_eq!(states(&tab), commits(2, true));
    // Saving again doesn't move it to what the names mean now.
    act(&mut tab, TaskAct::Save, &ctx)?;
    assert_eq!(kept(&tab)?, pinned);
    assert!(pinned[0].to != repo.tip("topic")?);

    // Unpinned and typed again is how it is moved. Reading, and a save refused for another
    // range, leave it to be resolved; the save that works gives it the commits of now.
    let window = tab.task_context.window.as_mut().ok_or("closed")?;
    window.draft.ranges = vec![range("main..topic")?];
    act(&mut tab, TaskAct::Refresh, &ctx)?;
    assert_eq!(kept(&tab)?, [range("main..topic")?]);
    let window = tab.task_context.window.as_mut().ok_or("closed")?;
    window.draft.ranges.push(range("main..nowhere")?);
    act(&mut tab, TaskAct::Save, &ctx)?;
    assert_eq!(kept(&tab)?[0], range("main..topic")?);
    let window = tab.task_context.window.as_mut().ok_or("closed")?;
    window.draft.ranges.pop();
    act(&mut tab, TaskAct::Save, &ctx)?;
    assert_eq!(kept(&tab)?[0].to, repo.tip("topic")?);
    assert_eq!(states(&tab), commits(1, false));

    // The branch gone: the window says so, and nothing about its history.
    repo.checkout("main")?;
    repo.git(&["branch", "-q", "-D", "topic"])?;
    act(&mut tab, TaskAct::Refresh, &ctx)?;
    assert_eq!(states(&tab), commits(1, false));
    Ok(())
}

/// A range that never was in the branch's history can't have left it, and `HEAD` is the
/// context's branch, not the one checked out where the window is open.
#[test]
fn a_range_of_other_branches_is_not_said_to_have_left() -> Result<(), String> {
    let repo = TestRepo::new("task range elsewhere")?;
    repo.branch("other", "main")?;
    repo.commit("o.txt", "o\n", "o")?;
    repo.checkout("main")?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.ranges = vec![range("main..other")?];
    act(&mut tab, TaskAct::Save, &ctx)?;
    let state = State::Commits {
        count: 1,
        left: false,
    };
    assert_eq!(states(&tab), [("main..other".to_owned(), state)]);

    act(&mut tab, TaskAct::Open(Some("other".to_owned())), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.ranges = vec![range("HEAD~1..HEAD")?];
    act(&mut tab, TaskAct::Save, &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("closed")?;
    assert_eq!(window.draft.ranges[0].to, repo.tip("other")?);
    assert_eq!(window.draft.ranges[0].from, repo.tip("main")?);
    Ok(())
}

/// Every way Git has to say "the branch checked out" means the context's branch here, its
/// upstream included.
#[test]
fn each_name_of_head_is_the_contexts_branch() -> Result<(), String> {
    let repo = TestRepo::new("task range head")?;
    let base = repo.tip("main")?;
    repo.branch("topic", "main")?;
    repo.commit("a.txt", "a\n", "a")?;
    let pushed = repo.tip("topic")?;
    repo.git(&["branch", "-q", "pushed", "topic"])?;
    repo.git(&["branch", "-q", "--set-upstream-to=pushed", "topic"])?;
    repo.commit("b.txt", "b\n", "b")?;
    let tip = repo.tip("topic")?;
    repo.checkout("main")?;
    for (spec, from) in [
        ("main..HEAD", &base),
        ("main..@", &base),
        ("@~2..HEAD", &base),
        ("HEAD~1..@", &pushed),
        ("@^..@", &pushed),
        ("@{u}..HEAD", &pushed),
        ("HEAD@{upstream}..HEAD", &pushed),
        ("@{1}..HEAD", &pushed),
        ("topic@{U}..topic", &pushed),
        // The branch checked out before, whichever that was: here `topic`.
        ("@{-1}~2..HEAD", &base),
    ] {
        let mut ranges = [range(spec)?];
        ranges::resolve(repo.path(), &refname("topic"), Some(&tip), &mut ranges)?;
        let [found] = ranges;
        assert_eq!((&found.from, &found.to), (from, &tip), "{spec}");
        assert!(found.on_branch, "{spec}");
    }
    Ok(())
}

/// A name that is no commit here is refused by name, and what was saved before stays.
#[test]
fn a_range_of_unknown_names_is_not_saved() -> Result<(), String> {
    let repo = TestRepo::new("task range unknown")?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.next_step = "kept".to_owned();
    act(&mut tab, TaskAct::Save, &ctx)?;
    let window = tab.task_context.window.as_mut().ok_or("not open")?;
    window.draft.ranges = vec![range("main..nowhere")?];
    act(&mut tab, TaskAct::Save, &ctx)?;
    let said = (tab.task_context.window.as_ref()).and_then(|w| w.said.clone());
    let (text, failed) = said.ok_or("nothing said")?;
    assert!(failed && text.contains("main..nowhere"), "{text}");
    let folder = store::folder(repo.path())?;
    let saved = store::load(&folder, &refname("main")).map_err(|p| format!("{p:?}"))?;
    let task = saved.ok_or("gone")?.task;
    assert_eq!(
        (task.next_step.as_str(), task.ranges.len()),
        ("kept", 0),
        "the one saved before"
    );
    Ok(())
}

/// A file edited by hand can't pass an option to Git, and one without ranges reads as before.
#[test]
fn ends_that_are_no_hashes_are_not_given_to_git() -> Result<(), String> {
    let repo = TestRepo::new("task range damaged")?;
    let tip = repo.tip("main")?;
    let odd = Range {
        spec: "a..b".into(),
        from: "--output=stolen".into(),
        to: tip.clone(),
        on_branch: true,
    };
    let gone = Range {
        spec: "c..d".into(),
        from: tip.clone(),
        to: "0123456789".repeat(4),
        on_branch: true,
    };
    let found = ranges::check(repo.path(), &[odd, gone], Some(&tip));
    assert!(found.iter().all(|(_, s)| *s == State::Missing), "{found:?}");
    // Git writes that file even though it then refuses the command.
    let written = std::fs::read_dir(repo.path())
        .map_err(|e| e.to_string())?
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("stolen"));
    assert!(!written, "the option was given to Git");
    let mut unresolved = [Range {
        spec: "--default..main".into(),
        ..Range::default()
    }];
    let refused = ranges::resolve(repo.path(), &refname("main"), Some(&tip), &mut unresolved);
    assert!(refused.is_err());
    let without = serde_json::to_string(&Task::default()).map_err(|e| e.to_string())?;
    assert!(!without.contains("ranges"), "{without}");
    Ok(())
}

/// A branch named like a tag is what is meant, not the tag Git would take.
#[test]
fn a_branch_goes_before_a_tag_of_its_name() -> Result<(), String> {
    let repo = TestRepo::new("task range tag")?;
    let base = repo.tip("main")?;
    repo.git(&["tag", "topic"])?;
    repo.git(&["tag", "v1"])?;
    // Git takes a name like this for the commit after its `-g`, unless there is such a ref.
    let described = format!("main..rel-g{}", &base[..8]);
    repo.branch("topic", "main")?;
    repo.commit("a.txt", "a\n", "a")?;
    let tip = repo
        .git(&["rev-parse", "refs/heads/topic"])?
        .trim()
        .to_owned();
    for spec in ["v1..topic", "topic~1..HEAD", "main..@"] {
        let mut ranges = [range(spec)?];
        ranges::resolve(repo.path(), &refname("topic"), Some(&tip), &mut ranges)?;
        assert_eq!((&ranges[0].from, &ranges[0].to), (&base, &tip), "{spec}");
    }
    repo.git(&["tag", described.trim_start_matches("main..")])?;
    let mut ranges = [range(&described)?];
    ranges::resolve(repo.path(), &refname("topic"), Some(&tip), &mut ranges)?;
    assert_eq!(ranges[0].to, tip);
    Ok(())
}

/// Through the window: Enter pins what is typed, Save takes what is still in the field too,
/// Compare opens what the end has on top of the start and shows the panel it opens in, and
/// the same names typed again wait to be looked up.
#[test]
fn ranges_are_pinned_compared_and_moved_in_the_window() -> Result<(), String> {
    use egui_kittest::{Harness, kittest::Queryable};
    let repo = TestRepo::new("task range window")?;
    repo.branch("topic", "main")?;
    repo.commit("a.txt", "a\n", "a")?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    act(&mut tab, TaskAct::Open(None), &ctx)?;
    let mut styled = false;
    let draw = move |ui: &mut egui::Ui, (tab, acts): &mut (RepoTab, Vec<Action>)| {
        if !std::mem::replace(&mut styled, true) {
            crate::theme::install_fonts(ui.ctx());
            egui_extras::install_image_loaders(ui.ctx());
            return;
        }
        tab.task_context_window(ui.ctx(), acts);
    };
    let mut h = Harness::builder()
        .with_size([700.0, 900.0])
        .build_ui_state(draw, (tab, Vec::new()));
    h.run_steps(3);
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    window.new_range = "main..topic".to_owned();
    h.run_steps(2);
    let pins = || h.get_all_by_label("Pin").last();
    pins().ok_or("no Pin button")?.click();
    h.run_steps(2);
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    assert_eq!(window.draft.ranges, [range("main..topic")?]);
    assert_eq!(window.new_range, "");
    assert!(
        h.query_by_label("its commits are looked up when you save")
            .is_some()
    );
    assert!(h.query_by_label("Compare").is_none());

    // Still in the field when saving.
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    window.new_range = "topic..main".to_owned();
    act(&mut h.state_mut().0, TaskAct::Save, &ctx)?;
    h.run_steps(3);
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    assert_eq!(window.draft.ranges.len(), 2);
    window.draft.ranges.pop();
    h.run_steps(2);
    assert!(h.query_by_label("1 commit").is_some());

    crate::repo::detail::responsive_tests::evidence(&mut h, "task-ranges");
    crate::settings::Settings::set_show_detail(&h.ctx, false);
    h.get_by_label("Compare").click();
    h.run_steps(2);
    assert!(crate::settings::Settings::get(&h.ctx).show_detail);
    let (main, topic) = (repo.tip("main")?, repo.tip("topic")?);
    let compared = h.state().1.iter().any(|a| {
        matches!(a, Action::Compare { base, target: Some(target), since_fork: true, .. }
            if *base == main && *target == topic)
    });
    assert!(compared);

    // However many are pinned, Save stays on the screen, also in a low window.
    h.set_size([700.0, 480.0].into());
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    let kept = window.draft.ranges.clone();
    for n in 1..20 {
        let long = format!("main~{n}..{}", "a-long-branch-name/".repeat(6));
        window.draft.ranges.push(range(&long)?);
    }
    h.run_steps(4);
    crate::repo::detail::responsive_tests::evidence(&mut h, "task-many-ranges");
    assert!(h.get_by_label("Save").rect().bottom() < 480.0);
    let right = |unpin: egui_kittest::Node<'_>| unpin.rect().right();
    let furthest = h.get_all_by_label("Unpin").map(right).fold(0.0, f32::max);
    assert!(furthest < 700.0, "{furthest}");
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    window.draft.ranges.clone_from(&kept);

    // Refused: the field keeps what is wrong in it, and a pin of the same names its commits.
    let (tab, _) = h.state_mut();
    let window = tab.task_context.window.as_mut().ok_or("shut")?;
    window.new_range = "main..topci".to_owned();
    act(tab, TaskAct::Save, &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("shut")?;
    assert_eq!(
        (&window.draft.ranges, &*window.new_range),
        (&kept, "main..topci")
    );
    assert!(window.said.as_ref().is_some_and(|(_, failed)| *failed));
    repo.checkout("main")?;
    repo.git(&["branch", "-q", "-D", "topic"])?;
    let window = tab.task_context.window.as_mut().ok_or("shut")?;
    window.new_range = "main..topic".to_owned();
    act(tab, TaskAct::Save, &ctx)?;
    let window = tab.task_context.window.as_ref().ok_or("shut")?;
    assert_eq!(window.draft.ranges, kept);

    // The same names again: what they mean now, once saved.
    let window = h.state_mut().0.task_context.window.as_mut().ok_or("shut")?;
    window.new_range = "main..topic".to_owned();
    assert!(window.pin_range());
    assert_eq!(window.draft.ranges, [range("main..topic")?]);
    Ok(())
}
