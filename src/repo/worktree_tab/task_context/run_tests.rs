//! Running a task context's commands, with the shell of this machine: one after the other, and
//! only where the branch is checked out.

use std::time::{Duration, Instant};

use super::tab_tests::{act, opened};
use super::{Draft, TaskAct, run};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::{Action, RepoTab};

/// Run by a shell: a line that fails stops the ones after it, also when it fails left of
/// `&&`, and its status is the script's.
#[test]
fn commands_run_one_after_the_other_until_one_fails() -> Result<(), String> {
    let ran = |commands: &str| -> Result<(String, Option<i32>), String> {
        let script = run::script(commands).ok_or("nothing to run")?;
        // The same once saved and opened again.
        let draft = Draft {
            commands: commands.to_owned(),
            ..Draft::default()
        };
        let again = Draft::of(&draft.task()).commands;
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
    // A `#` in a word or in quotes begins no comment.
    assert_eq!(
        ran("printf '<%s>' '#12' a#b \\\n  --all")?,
        ("<#12><a#b><--all>".into(), Some(0))
    );
    assert_eq!(ran("echo a # note \\\nfalse")?, ("a\n".into(), Some(1)));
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
/// branch is checked out. There it stops at the command that fails.
#[test]
fn commands_run_in_a_terminal_only_where_the_branch_is_checked_out() -> Result<(), String> {
    let repo = TestRepo::new("task run")?;
    repo.git(&["branch", "other"])?;
    let ctx = egui::Context::default();
    let mut tab = opened(&repo, &ctx)?;
    let run = |tab: &mut RepoTab, branch: &str| -> Result<usize, String> {
        act(tab, TaskAct::Open(Some(branch.to_owned())), &ctx)?;
        let window = tab.task_context.window.as_mut().ok_or("not open")?;
        // The trap runs once the commands have ended, however they did.
        window.draft.commands =
            "trap 'touch ended' EXIT\ntouch one && false\ntouch after\n".to_owned();
        tab.apply(Action::TaskContext(TaskAct::Run), &ctx);
        Ok(tab.terminals.len())
    };
    assert_eq!(run(&mut tab, "other")?, 0, "not checked out here");
    let opened = run(&mut tab, "main")?;
    let label = tab.terminals.shells().last().map(|t| t.shell.clone());
    let error = tab.terminals.error().map(str::to_owned);
    let made = |name: &str| repo.path().join(name).exists();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !made("ended") && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let made = (made("one"), made("ended"), made("after"));
    tab.terminals.clear();
    assert_eq!((opened, error), (1, None));
    assert_eq!(label.as_deref(), Some("main"));
    assert_eq!(made, (true, true, false));
    Ok(())
}
