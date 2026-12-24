//! Real repositories: a `main` that commits are picked onto, and a branch they are picked from.

use super::rehearse::{Outcome, Rehearse, rehearse};
use super::*;
use crate::git::fixture::Repo;
use crate::git::{RunStop, Tested, Verdict};

const BASE: &str = "use x;\n\nfn run() {\n    one();\n    two();\n    three();\n}\n";

fn repo(name: &str) -> Result<Repo, String> {
    let repo = Repo::new(name)?;
    repo.commit("base", &[("run.rs", Some(BASE)), ("b.txt", Some("b\n"))])?;
    repo.git(&["checkout", "-q", "-b", "feature"])?;
    Ok(repo)
}

fn ask(repo: &Repo, commit: &str) -> Result<Plan, String> {
    plan(repo.path(), commit, "main", &Limits::default())
}

/// The suggested commits, and the others.
fn sides(plan: &Plan) -> (Vec<&Earlier>, Vec<&str>) {
    let (suggested, others): (Vec<_>, Vec<_>) = plan.earlier.iter().partition(|e| e.suggested());
    let others = others.iter().map(|e| e.commit.summary.as_str()).collect();
    (suggested, others)
}

/// The suggested commits with their clues, `needed by` left out.
fn clues(plan: &Plan) -> Vec<(&str, Vec<&Clue>)> {
    sides(plan)
        .0
        .into_iter()
        .map(|s| {
            (
                s.commit.summary.as_str(),
                s.clues.iter().map(|(_, c)| c).collect(),
            )
        })
        .collect()
}

fn file(path: &str) -> Clue {
    Clue::File { path: path.into() }
}

fn written(path: &str, line: u32) -> Written {
    Written {
        path: path.into(),
        lines: vec![(line, line)],
        then: path.into(),
    }
}

#[test]
fn a_helper_introduced_earlier_is_suggested_with_its_name() -> Result<(), String> {
    let repo = repo("plan-symbol")?;
    let helper = repo.commit("helper", &[("util.rs", Some("pub fn tidy_up() {}\n"))])?;
    repo.commit("unrelated", &[("b.txt", Some("c\n"))])?;
    let calls = BASE.replace("three();\n", "three();\n    tidy_up();\n");
    let picked = repo.commit("call it", &[("run.rs", Some(&calls))])?;
    let plan = ask(&repo, &picked)?;
    let clue = Clue::Symbol {
        name: "tidy_up".into(),
        used: ("run.rs".into(), 7),
        defined: ("util.rs".into(), 1),
    };
    assert_eq!(clue.evidence(), crate::insights::Evidence::Inferred);
    assert_eq!(clues(&plan), [("helper", vec![&clue])]);
    assert_eq!(plan.earlier[0].commit.hash, helper);
    assert_eq!(plan.earlier[0].clues[0].0, picked);
    assert_eq!(sides(&plan).1, ["unrelated"]);
    assert!(!plan.earlier.iter().any(|e| e.same_there));
    assert_eq!((plan.landed, plan.gaps), (None, vec![]));
    let tips = vec![
        ("main".to_owned(), repo.rev("main")?),
        (PICKED.to_owned(), picked),
    ];
    assert_eq!(plan.provenance.tips, tips);
    Ok(())
}

#[test]
fn a_name_the_target_has_needs_nothing() -> Result<(), String> {
    let repo = repo("plan-known")?;
    // Whatever the user has `git grep` and `git diff` print.
    repo.git(&["config", "grep.lineNumber", "true"])?;
    repo.git(&["config", "grep.column", "true"])?;
    repo.git(&["config", "diff.interHunkContext", "9"])?;
    repo.commit("again", &[("util.rs", Some("pub fn three() {}\n"))])?;
    let picked = repo.commit("use", &[("c.rs", Some("fn other() { three(); }\n"))])?;
    assert_eq!(clues(&ask(&repo, &picked)?), []);
    Ok(())
}

#[test]
fn lines_and_files_are_followed_to_what_those_need() -> Result<(), String> {
    let repo = repo("plan-lines")?;
    let first = BASE.replace("two();", "two(1);");
    let a = repo.commit("a", &[("run.rs", Some(&first))])?;
    let second = first.replace("two(1);", "two(1, 2);");
    let b = repo.commit("b", &[("run.rs", Some(&second)), ("new.txt", Some("n\n"))])?;
    let picked = repo.commit("c", &[("new.txt", Some("n\nm\n"))])?;
    let plan = ask(&repo, &picked)?;
    let beside = Clue::Beside(written("new.txt", 1));
    let (wrote, made) = (Clue::Lines(written("run.rs", 5)), file("new.txt"));
    assert_eq!(
        clues(&plan),
        [("a", vec![&wrote]), ("b", vec![&made, &beside])]
    );
    assert_eq!(plan.earlier[0].commit.hash, a);
    // The one is needed by the other, not by the commit picked.
    assert_eq!(plan.earlier[0].clues[0].0, b);
    assert!(!plan.earlier[1].weak());
    // Asked of nothing but the commit picked, that is said.
    let limits = Limits {
        max_followed: 0,
        ..Limits::default()
    };
    let short = super::plan(repo.path(), &picked, "main", &limits)?;
    assert_eq!(short.gaps, [Gap::Unfollowed(1)]);
    assert_eq!(sides(&short).1, ["a"]);
    Ok(())
}

#[test]
fn neighbouring_lines_alone_are_a_weak_sign() -> Result<(), String> {
    let repo = repo("plan-beside")?;
    let near = BASE.replace("two();", "two(1);");
    repo.commit("near", &[("run.rs", Some(&near))])?;
    let far = near.replace("use x;", "use y;");
    repo.commit("far", &[("run.rs", Some(&far))])?;
    let next = far.replace("    three();\n", "    three(3);\n");
    let picked = repo.commit("next", &[("run.rs", Some(&next))])?;
    let plan = ask(&repo, &picked)?;
    let beside = Clue::Beside(written("run.rs", 5));
    assert_eq!(clues(&plan), [("near", vec![&beside])]);
    assert!(plan.earlier[0].weak());
    Ok(())
}

#[test]
fn what_the_target_has_already_is_not_suggested_unless_it_is_gone_again() -> Result<(), String> {
    let repo = repo("plan-already")?;
    let made = repo.commit("make", &[("new.txt", Some("n\n"))])?;
    let picked = repo.commit("change", &[("new.txt", Some("m\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    repo.commit("on main", &[("b.txt", Some("other\n"))])?;
    repo.git(&["cherry-pick", &made])?;
    let plan = ask(&repo, &picked)?;
    let [there] = &plan.earlier[..] else {
        return Err(format!("{plan:?}"));
    };
    assert!(there.same_there && !there.suggested());
    assert_eq!(plan.landed, None);
    // The commit itself, there under another hash, then in the target's own history.
    assert_eq!(
        ask(&repo, &made)?.landed,
        Some(Landed::As(repo.rev("main")?))
    );
    assert_eq!(ask(&repo, "main")?.landed, Some(Landed::Itself));
    // Reverted there, the file it made is missing again.
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    let plan = ask(&repo, &picked)?;
    assert!(plan.earlier[0].same_there && plan.earlier[0].suggested());
    assert!(clues(&plan)[0].1.contains(&&file("new.txt")));
    Ok(())
}

#[test]
fn merges_are_refused_and_a_short_reading_is_said() -> Result<(), String> {
    let repo = repo("plan-limits")?;
    for n in ["1\n", "2\n", "3\n"] {
        repo.commit(n.trim(), &[("b.txt", Some(n))])?;
    }
    let picked = repo.commit("last", &[("b.txt", Some("4\n"))])?;
    let limits = Limits {
        max_commits: 2,
        ..Limits::default()
    };
    let plan = plan(repo.path(), &picked, "main", &limits)?;
    assert_eq!(plan.gaps, [Gap::Commits(2)]);
    let suggested: Vec<&str> = clues(&plan).iter().map(|(summary, _)| *summary).collect();
    assert_eq!(suggested, ["2", "3"]);
    repo.git(&["checkout", "-q", "main"])?;
    repo.commit("aside", &[("c.txt", Some("c\n"))])?;
    repo.git(&["merge", "-q", "--no-edit", "feature"])?;
    repo.git(&["branch", "old", "feature~2"])?;
    let refused = super::plan(repo.path(), "main", "old", &Limits::default());
    assert_eq!(
        refused.err().as_deref(),
        Some(crate::i18n::text("cherry-plan-error-merge"))
    );
    Ok(())
}

#[test]
fn a_file_with_many_lines_changed_is_not_read_for_names() -> Result<(), String> {
    let repo = repo("plan-large")?;
    let large = "fn made_here() {}\n".repeat(20);
    let small = [
        ("large.rs", Some(large.as_str())),
        ("s.rs", Some("fn small_one() {}\n")),
    ];
    repo.commit("both", &small)?;
    let uses = "fn it() { made_here(); small_one(); }\n";
    let picked = repo.commit("use", &[("u.rs", Some(uses))])?;
    let limits = Limits {
        max_file_lines: 10,
        ..Limits::default()
    };
    let plan = plan(repo.path(), &picked, "main", &limits)?;
    assert_eq!(plan.gaps, [Gap::LargeFiles(1)]);
    let names: Vec<&str> = plan.earlier[0]
        .clues
        .iter()
        .filter_map(|(_, c)| match c {
            Clue::Symbol { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["small_one"]);
    // The one picked can have such a file too.
    let lines = "fn it() { small_one(); }\n".repeat(20);
    let picked = repo.commit("many", &[("many.rs", Some(&lines))])?;
    let plan = super::plan(repo.path(), &picked, "main", &limits)?;
    assert_eq!(plan.gaps, [Gap::LargeFiles(2)]);
    Ok(())
}

#[test]
fn files_without_lines_are_traced_as_a_whole() -> Result<(), String> {
    let repo = repo("plan-whole")?;
    // Whatever the user has `git log` do with a single file.
    repo.git(&["config", "log.follow", "true"])?;
    repo.git(&["config", "diff.ignoreSubmodules", "all"])?;
    repo.git(&["config", "submodule.sub.ignore", "all"])?;
    repo.git(&["config", "submodule.sub.path", "sub"])?;
    let submodule = |to: &str, message: &str| -> Result<String, String> {
        let entry = format!("160000,{},sub", to.repeat(40));
        repo.git(&["update-index", "--add", "--cacheinfo", &entry])?;
        repo.git(&["commit", "-q", "-m", message])?;
        repo.rev("HEAD")
    };
    repo.git(&["checkout", "-q", "main"])?;
    // Its folder, or it would count as deleted.
    std::fs::create_dir(repo.path().join("sub")).map_err(|e| e.to_string())?;
    submodule("1", "add sub")?;
    repo.commit("logo", &[("logo.png", Some("\0one"))])?;
    repo.git(&["checkout", "-q", "-B", "feature"])?;
    submodule("2", "bump")?;
    repo.commit("logo 2", &[("logo.png", Some("\0two"))])?;
    repo.commit("aside", &[("b.txt", Some("c\n"))])?;
    let whole = |path: &str| Clue::Whole { path: path.into() };
    let bump = submodule("3", "bump again")?;
    let plan = ask(&repo, &bump)?;
    assert_eq!(clues(&plan), [("bump", vec![&whole("sub")])]);
    assert!(!plan.earlier[0].weak() && plan.gaps.is_empty());
    let logo = repo.commit("logo 3", &[("logo.png", Some("\0three"))])?;
    assert_eq!(
        clues(&ask(&repo, &logo)?),
        [("logo 2", vec![&whole("logo.png")])]
    );
    Ok(())
}

#[test]
fn files_are_found_by_their_name_as_it_is() -> Result<(), String> {
    let repo = repo("plan-names")?;
    let odd = if cfg!(windows) {
        "ü x [a].txt"
    } else {
        "ü \"x\" [a].txt"
    };
    repo.commit("make", &[(odd, Some("1\n2\n3\n"))])?;
    let picked = repo.commit("change", &[(odd, Some("1\nX\n3\n"))])?;
    let plan = ask(&repo, &picked)?;
    let wrote = Clue::Lines(written(odd, 2));
    assert_eq!(clues(&plan), [("make", vec![&file(odd), &wrote])]);
    Ok(())
}

#[test]
fn lines_are_numbered_as_in_the_file_whatever_shows_it() -> Result<(), String> {
    let repo = repo("plan-textconv")?;
    repo.commit("other", &[("a.nb", Some("1\n2\n3\n4\n5\n6\n"))])?;
    repo.git(&["branch", "-f", "main"])?;
    repo.commit("aside", &[("a.nb", Some("1\nX\n3\n4\n5\n6\n"))])?;
    repo.commit("wrote", &[("a.nb", Some("1\nX\n3\n4\nY\n6\n"))])?;
    let picked = repo.commit("change", &[("a.nb", Some("1\nX\n3\n4\nZ\n6\n"))])?;
    // As shown, the file starts three lines later.
    repo.git(&["config", "diff.nb.textconv", "sed 1,3d"])?;
    let attributes = repo.path().join(".git/info/attributes");
    std::fs::write(attributes, "*.nb diff=nb\n").map_err(|e| e.to_string())?;
    let plan = ask(&repo, &picked)?;
    let lines = Clue::Lines(written("a.nb", 5));
    assert_eq!(clues(&plan), [("wrote", vec![&lines])]);
    Ok(())
}

#[test]
fn a_file_moved_is_followed_and_one_deleted_needs_nothing() -> Result<(), String> {
    let repo = repo("plan-moved")?;
    let text = "one\ntwo\nthree\nfour\nfive\n";
    repo.commit("make", &[("old.txt", Some(text)), ("tmp.txt", Some("t\n"))])?;
    let moved = text.replace("three", "3");
    let files = [
        ("old.txt", None),
        ("new.txt", Some(moved.as_str())),
        ("tmp.txt", None),
    ];
    let picked = repo.commit("move", &files)?;
    let plan = ask(&repo, &picked)?;
    let lines = Clue::Lines(written("old.txt", 3));
    assert_eq!(clues(&plan), [("make", vec![&file("old.txt"), &lines])]);
    // The other file alone, which the target doesn't have, is as good as deleted there.
    repo.git(&["reset", "-q", "--hard", "HEAD~1"])?;
    let picked = repo.commit("tidy", &[("tmp.txt", None)])?;
    assert_eq!(clues(&ask(&repo, &picked)?), []);
    Ok(())
}

#[test]
fn a_name_is_from_the_branch_that_uses_it() -> Result<(), String> {
    let repo = repo("plan-parallel")?;
    let helper = [("util.rs", Some("pub fn tidy_up() {}\n"))];
    repo.git(&["checkout", "-q", "-b", "other"])?;
    let first = repo.commit("helper", &helper)?;
    repo.commit("aside", &[("b.txt", Some("c\n"))])?;
    repo.git(&["checkout", "-q", "feature"])?;
    repo.commit("start", &[("s.txt", Some("s\n"))])?;
    repo.git(&["cherry-pick", &first])?;
    let here = repo.rev("HEAD")?;
    repo.commit("go", &[("go.rs", Some("pub fn go_on() { tidy_up(); }\n"))])?;
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "other"])?;
    let picked = repo.commit("use", &[("use.rs", Some("fn all() { go_on(); }\n"))])?;
    let plan = ask(&repo, &picked)?;
    let needed: Vec<&str> = sides(&plan)
        .0
        .iter()
        .map(|e| e.commit.hash.as_str())
        .collect();
    assert!(needed.contains(&here.as_str()), "{plan:?}");
    assert!(!needed.contains(&first.as_str()));
    Ok(())
}

#[test]
fn submodules_are_compared_whatever_is_configured() -> Result<(), String> {
    let repo = repo("plan-submodules")?;
    let at = |n: &str| {
        let entry = format!("160000,{},sub", n.repeat(40));
        repo.git(&["update-index", "--add", "--cacheinfo", &entry])?;
        repo.git(&["commit", "-q", "-m", n])?;
        repo.rev("HEAD")
    };
    repo.git(&["checkout", "-q", "main"])?;
    at("1")?;
    repo.git(&["branch", "-f", "feature"])?;
    at("9")?;
    repo.git(&["checkout", "-q", "-f", "feature"])?;
    at("2")?;
    let picked = at("3")?;
    repo.git(&["config", "diff.ignoreSubmodules", "all"])?;
    let plan = ask(&repo, &picked)?;
    let whole = Clue::Whole { path: "sub".into() };
    assert_eq!(clues(&plan), [("2", vec![&whole])]);
    // Without their commits, whether they really conflict can't be told in a scratch worktree.
    let (outcome, _) = play(&repo, &[&picked], None)?;
    let Outcome::Stopped { submodules, .. } = outcome else {
        return Err(format!("{outcome:?}"));
    };
    assert_eq!(submodules, ["sub"]);
    Ok(())
}

#[test]
fn a_title_made_to_look_like_a_commit_is_only_a_title() -> Result<(), String> {
    let repo = repo("plan-forged")?;
    let title = "Tidy\u{1e}>\u{1f}--output=b.txt\u{1f}\u{1f}Alice\u{1f}1\u{1f}Tidy";
    repo.commit(title, &[("n.txt", Some("n\n"))])?;
    let picked = repo.commit("change", &[("n.txt", Some("m\n"))])?;
    let plan = ask(&repo, &picked)?;
    assert_eq!(plan.earlier.len(), 1);
    assert_eq!(plan.earlier[0].commit.summary, title);
    Ok(())
}

/// Plays `picks` onto `main` and checks that nothing else moved and nothing is left.
fn play(
    repo: &Repo,
    picks: &[&str],
    command: Option<&str>,
) -> Result<(Outcome, Option<Tested>), String> {
    let state = || -> Result<_, String> {
        Ok((
            repo.git(&["for-each-ref"])?,
            repo.git(&["status", "--porcelain=v2", "--branch"])?,
        ))
    };
    let before = state()?;
    let what = Rehearse {
        target: repo.rev("main")?,
        picks: picks.iter().map(|&p| p.to_owned()).collect(),
        command: command.map(str::to_owned),
    };
    let done = rehearse(repo.path(), &what, &RunStop::default())?;
    assert_eq!(state()?, before);
    assert_eq!((repo.worktree_count()?, repo.scratch_left()), (1, 0));
    assert_eq!((&done.played, &done.left), (&what, &None));
    Ok((done.outcome, done.tested))
}

#[test]
fn a_rehearsal_stops_without_the_prerequisite_and_passes_with_it() -> Result<(), String> {
    let repo = repo("plan-rehearse")?;
    let a = repo.commit("a", &[("b.txt", Some("b2\n"))])?;
    let c = repo.commit("c", &[("b.txt", Some("b3\n")), ("n.txt", Some("n\n"))])?;
    // A hook of the repository would refuse every commit.
    let hook = repo.path().join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").map_err(|e| e.to_string())?;
    // So would one of its configuration, for a Git that knows those.
    repo.git(&["config", "hook.no.event", "prepare-commit-msg"])?;
    repo.git(&["config", "hook.no.command", "exit 1"])?;
    let off = super::rehearse::configured_hooks_off(repo.path());
    assert!(off.contains(&"hook.no.enabled=false".to_owned()));
    let (alone, tested) = play(&repo, &[&c], Some("true"))?;
    let stopped = Outcome::Stopped {
        step: 1,
        commit: c.clone(),
        files: vec!["b.txt".into()],
        submodules: vec![],
    };
    assert_eq!((alone, tested), (stopped, None));
    let (both, tested) = play(&repo, &[&a, &c], Some("cat b.txt; test -f n.txt"))?;
    let Outcome::Clean {
        tip,
        files,
        landed,
        empty,
    } = both
    else {
        return Err(format!("not clean: {both:?}"));
    };
    assert_eq!(repo.tree(&tip)?, repo.tree(&c)?);
    let files: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["b.txt", "n.txt"]);
    assert_eq!((landed, empty), (vec![a, c.clone()], vec![]));
    let ran = Tested::Ran {
        verdict: Verdict::Good,
        code: Some(0),
        lines: vec!["b3".into()],
    };
    assert_eq!(tested, Some(ran));
    let (_, failed) = play(&repo, &[&repo.rev("feature~1")?], Some("exit 3"))?;
    assert!(matches!(
        failed,
        Some(Tested::Ran {
            verdict: Verdict::Bad,
            code: Some(3),
            ..
        })
    ));
    Ok(())
}

#[test]
fn a_commit_with_nothing_left_to_change_is_told_apart() -> Result<(), String> {
    let repo = repo("plan-empty")?;
    let a = repo.commit("a", &[("b.txt", Some("b2\n"))])?;
    let c = repo.commit("c", &[("n.txt", Some("n\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    repo.commit("same", &[("b.txt", Some("b2\n")), ("o.txt", Some("o\n"))])?;
    let (outcome, _) = play(&repo, &[&a, &c], None)?;
    let Outcome::Clean { landed, empty, .. } = outcome else {
        return Err(format!("not clean: {outcome:?}"));
    };
    assert_eq!((landed, empty), (vec![c], vec![a]));
    Ok(())
}

#[test]
fn a_stopped_rehearsal_leaves_nothing() -> Result<(), String> {
    let repo = repo("plan-stopped")?;
    let picked = repo.commit("c", &[("n.txt", Some("n\n"))])?;
    let stop = RunStop::default();
    stop.stop();
    let what = Rehearse {
        target: repo.rev("main")?,
        picks: vec![picked],
        command: None,
    };
    let error = rehearse(repo.path(), &what, &stop).err();
    assert_eq!(
        error.as_deref(),
        Some(crate::i18n::text("cherry-plan-error-stopped"))
    );
    assert_eq!((repo.worktree_count()?, repo.scratch_left()), (1, 0));
    Ok(())
}
