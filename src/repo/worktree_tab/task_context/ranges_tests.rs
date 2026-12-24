//! Pinned commit ranges and running the commands, on real repositories: a pin stays on the
//! commits it was saved with, and the commands run only where the branch is checked out.

use super::ranges::{self, Range, State};
use super::store::{self, Task};
use super::tab_tests::{act, opened};
use super::{TaskAct, refname, run};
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

/// Run by a shell: a line that fails stops the ones after it, also when it fails left of
/// `&&`, and its status is the script's.
#[cfg(unix)]
#[test]
fn commands_run_one_after_the_other_until_one_fails() -> Result<(), String> {
    let ran = |commands: &str| -> Result<(String, Option<i32>), String> {
        let script = run::script(commands).ok_or("nothing to run")?;
        // The same once saved and opened again.
        let draft = super::Draft {
            commands: commands.to_owned(),
            ..super::Draft::default()
        };
        let again = super::Draft::of(&draft.task()).commands;
        assert_eq!(run::script(&again).as_ref(), Some(&script), "{commands:?}");
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &script])
            .output()
            .map_err(|e| e.to_string())?;
        Ok((
            String::from_utf8_lossy(&out.stdout).into_owned(),
            out.status.code(),
        ))
    };
    assert_eq!(
        ran(" echo 'a  b' \n\n# a note\n x=1\n echo $x")?,
        ("a  b\n1\n".into(), Some(0))
    );
    assert_eq!(
        ran("echo a\nfalse && echo b\necho c")?,
        ("a\n".into(), Some(1))
    );
    assert_eq!(ran("(exit 3)\necho c")?, (String::new(), Some(3)));
    assert_eq!(ran("echo a \\\n  b\necho c")?, ("a b\nc\n".into(), Some(0)));
    assert_eq!(
        ran("echo src/\\\nmain.rs")?,
        ("src/main.rs\n".into(), Some(0))
    );
    assert_eq!(
        ran("printf '<%s>' one\\\n --all \\ \n\nprintf '<%s>' two")?,
        ("<one><--all><two>".into(), Some(0))
    );
    // Nothing goes on after these, so what follows is a command of its own.
    assert_eq!(
        ran("# built in C:\\work\\\nfalse")?,
        (String::new(), Some(1))
    );
    assert_eq!(ran("echo a\\\\\nfalse")?, ("a\\\n".into(), Some(1)));
    assert_eq!(run::script(" \n "), None);
    Ok(())
}

/// Run opens one terminal tab, with the commands' branch as its name, and only where that
/// branch is checked out.
#[cfg(unix)]
#[test]
fn commands_run_in_a_terminal_only_where_the_branch_is_checked_out() -> Result<(), String> {
    let repo = TestRepo::new("task run")?;
    repo.git(&["branch", "other"])?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    let run = |tab: &mut RepoTab, branch: &str| -> Result<usize, String> {
        act(tab, TaskAct::Open(Some(branch.to_owned())), &ctx)?;
        let window = tab.task_context.window.as_mut().ok_or("not open")?;
        window.draft.commands = "true\n".to_owned();
        tab.apply(Action::TaskContext(TaskAct::Run), &ctx);
        Ok(tab.terminals.len())
    };
    assert_eq!(run(&mut tab, "other")?, 0, "not checked out here");
    let opened = run(&mut tab, "main")?;
    let label = tab.terminals.shells().last().map(|t| t.shell.clone());
    let error = tab.terminals.error().map(str::to_owned);
    tab.terminals.clear();
    assert_eq!((opened, error), (1, None));
    assert_eq!(label.as_deref(), Some("main"));
    Ok(())
}
