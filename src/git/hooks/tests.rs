use super::*;

const START: &str = r#"{"event":"child_start","sid":"S1","child_id":0,"child_class":"hook","hook_name":"pre-commit","argv":[".git/hooks/pre-commit"]}"#;

#[test]
fn the_failed_hook_is_named_with_its_exit_code() {
    let events = format!(
        "{START}\n{}\n",
        r#"{"event":"child_exit","sid":"S1","child_id":0,"code":3}"#
    );
    assert_eq!(
        failed_hook(&events, &["commit"]),
        Some(FailedHook {
            name: "pre-commit".into(),
            code: 3
        })
    );
}

/// A hook that passed is no failure, nor is a program that isn't a hook (a pager, gpg),
/// nor what a git run by the hook itself started (another `sid`).
#[test]
fn hooks_that_passed_and_other_programs_are_not_named() {
    let events = [
        START,
        r#"{"event":"child_exit","sid":"S1","child_id":0,"code":0}"#,
        r#"{"event":"child_start","sid":"S1","child_id":1,"child_class":"?","argv":["gpg"]}"#,
        r#"{"event":"child_exit","sid":"S1","child_id":1,"code":2}"#,
        r#"{"event":"child_exit","sid":"S1/S2","child_id":0,"code":1}"#,
        "not json",
        "",
    ]
    .join("\n");
    assert_eq!(failed_hook(&events, &["commit"]), None);
}

/// git goes on whatever `post-checkout` exits with inside a rebase, or `post-commit` in a
/// cherry-pick: a rebase stopped on a conflict is not that hook's doing.
#[test]
fn hooks_git_ignores_are_never_named() {
    let events = |name: &str| {
        format!(
            "{}\n{}",
            format_args!(
                r#"{{"event":"child_start","sid":"S","child_id":1,"child_class":"hook","hook_name":"{name}"}}"#
            ),
            r#"{"event":"child_exit","sid":"S","child_id":1,"code":2}"#
        )
    };
    assert_eq!(
        failed_hook(&events("post-checkout"), &["rebase", "main"]),
        None
    );
    assert_eq!(
        failed_hook(&events("post-commit"), &["cherry-pick", "a..b"]),
        None
    );
    assert_eq!(failed_hook(&events("post-merge"), &["pull"]), None);
    let checkout = failed_hook(&events("post-checkout"), &["checkout", "main", "--"]);
    assert_eq!(checkout.map(|h| h.code), Some(2));
}

#[test]
fn an_older_git_names_the_hook_by_its_program() {
    let events = concat!(
        r#"{"event":"child_start","sid":"S","child_id":4,"child_class":"hook","argv":["/my hooks/pre-push"]}"#,
        "\n",
        r#"{"event":"child_exit","sid":"S","child_id":4,"code":1}"#,
    );
    assert_eq!(
        failed_hook(events, &["push"]).map(|h| h.name),
        Some("pre-push".to_owned())
    );
}

#[test]
fn the_explanation_names_the_hook_and_says_how_to_skip_it() {
    let hook = FailedHook {
        name: "pre-commit".into(),
        code: 1,
    };
    let text = hook.explain("  lint: 2 problems ✗\n", &["commit", "-m", "x"]);
    assert_eq!(
        text,
        "the pre-commit hook stopped it (exit code 1)\nlint: 2 problems ✗\n\
         Tick Skip hooks in the commit box to commit once without them."
    );
    let push = FailedHook {
        name: "pre-push".into(),
        code: 1,
    };
    let args = ["-c", "push.default=simple", "push", "-u", "o", "main"];
    assert!(
        push.explain("", &args)
            .ends_with("to push once without it.")
    );
    // A merge's commit-msg can't be skipped from the app: no hint.
    let merge = FailedHook {
        name: "commit-msg".into(),
        code: 2,
    };
    assert_eq!(
        merge.explain("", &["merge", "x"]),
        "the commit-msg hook stopped it (exit code 2)"
    );
    let after = FailedHook {
        name: "post-checkout".into(),
        code: 9,
    }
    .explain("", &["checkout", "main", "--"]);
    assert_eq!(
        after,
        "it was done, but the post-checkout hook failed afterwards (exit code 9)"
    );
}

#[test]
fn only_commands_that_run_hooks_are_traced() {
    assert!(wants_trace(&["commit", "-m", "x"]));
    assert!(wants_trace(&[
        "-c",
        "push.default=simple",
        "push",
        "-u",
        "o"
    ]));
    assert!(wants_trace(&["--literal-pathspecs", "checkout", "--", "a"]));
    assert!(!wants_trace(&["add", "-A"]));
    assert!(!wants_trace(&["-c", "commit", "status"]));
    assert!(!wants_trace(&[]));
}

#[test]
fn the_events_are_split_off_the_error_output() {
    let stderr = format!("oops ✗\n\n{MARK}\n{START}\n");
    let (err, events) = split_trace(stderr.as_bytes());
    assert_eq!(String::from_utf8_lossy(&err), "oops ✗\n");
    assert_eq!(events.trim(), START);
    let (plain, none) = split_trace(b"no events");
    assert_eq!((plain.as_slice(), none.as_str()), (&b"no events"[..], ""));
}

/// The script run for a repository elsewhere (in WSL, over SSH), run here by `sh`: the
/// command's error output comes back as it was, the hook's events after it.
#[cfg(unix)]
#[test]
fn the_script_for_elsewhere_passes_the_hook_events_back() {
    let dir = std::env::temp_dir().join(format!("gitcraft-hook-sh ✓-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let git = |args: &[&str]| super::super::run(Some(&dir), args);
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
    ] {
        assert!(git(args).is_ok(), "{args:?}");
    }
    let hook = dir.join(".git/hooks/pre-commit");
    let _ = std::fs::write(&hook, "#!/bin/sh\necho 'nope ✗' >&2\nexit 4\n");
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755));
    let words: Vec<String> = ["commit", "--allow-empty", "-m", "it's ünï"]
        .into_iter()
        .map(crate::remote::sh_quote)
        .collect();
    let shell_temp = dir.join(".git").join("shell temp ✓");
    let _ = std::fs::create_dir_all(&shell_temp);
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg(traced_script(&words.join(" ")))
        .env("T", &shell_temp)
        .current_dir(&dir)
        .output();
    let left = std::fs::read_dir(&shell_temp).map_or(0, |d| d.count());
    // Without the shell's folder, git just runs: the command's error output alone.
    let untraced = std::process::Command::new("sh")
        .arg("-c")
        .arg(traced_script(&words.join(" ")))
        .env_remove("T")
        .current_dir(&dir)
        .output();
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(out) = out else {
        return;
    };
    let (err, events) = split_trace(&out.stderr);
    assert_eq!(left, 0, "the events file was left behind");
    let untraced = untraced.map_or(String::new(), |o| {
        String::from_utf8_lossy(&o.stderr).into_owned()
    });
    assert_eq!(untraced.trim(), "nope ✗");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&err).trim(), "nope ✗");
    assert_eq!(
        failed_hook(&events, &["commit", "--allow-empty"]),
        Some(FailedHook {
            name: "pre-commit".into(),
            code: 4
        })
    );
}
#[test]
fn push_output_stays_private_without_complete_hook_free_evidence() {
    use super::push_output_private;
    let start = r#"{"event":"start","sid":"root"}"#;
    let end = r#"{"event":"exit","sid":"root","code":0}"#;
    assert!(!push_output_private(Some(&format!("{start}\n{end}"))));
    for trace in [None, Some(""), Some(start), Some("not json"), Some(end)] {
        assert!(push_output_private(trace));
    }
    for code in [0, 3] {
        let events = format!(
            "{start}\n{{\"event\":\"child_start\",\"sid\":\"root\",\"child_id\":0,\"child_class\":\"hook\",\"hook_name\":\"pre-push\"}}\n{{\"event\":\"child_exit\",\"sid\":\"root\",\"child_id\":0,\"code\":{code}}}\n{end}"
        );
        assert!(push_output_private(Some(&events)));
    }
}

#[test]
fn only_reads_are_known_to_leave_nothing_running() {
    for args in [
        &["-C", "/tmp/x", "-c", "a=b", "status", "--porcelain"][..],
        &["--no-lazy-fetch", "cat-file", "--batch"],
        &["config", "--get", "user.name"],
        &["remote"],
        &["remote", "-v"],
        &["diff", "--cached", "--no-textconv", "--", "a"],
        &[
            "diff",
            "--no-index",
            "--no-textconv",
            "--",
            "/dev/null",
            "a",
        ],
        &["diff", "--numstat", "--end-of-options", "a", "b", "--", "c"],
        &["show", "-s", "--format=%B", "a"],
        &["show", "--end-of-options", "a:b"],
        &["show", "--no-textconv", "a"],
        &["log", "--format=%H", "--", "-p"],
        &["log", "--diff-merges=first-parent", "--numstat", "-M"],
        &["show", "--end-of-options", ":0:a"],
        &["show", "--end-of-options", "a:b", "c:d"],
        &["blame", "--no-textconv", "a"],
        &["describe", "--tags"],
        &["remote", "get-url", "--push", "origin"],
        &["worktree", "list", "--porcelain"],
        &["stash", "list"],
        &["symbolic-ref", "--short", "-q", "HEAD"],
    ] {
        assert!(leaves_nothing(args), "{args:?}");
    }
    for args in [
        &["commit", "-m", "status"][..],
        &["checkout", "main"],
        &["fetch"],
        &["gc", "--auto"],
        &["remote", "update"],
        &["remote", "-v", "update"],
        &["diff", "--", "--cached"],
        &["diff", "--cached", "--", "a"],
        &["show", "--format=%B", "a", "--", "b:c"],
        &["show", "--numstat", "-p", "a"],
        &["show", ":/a: b"],
        &["show", "a:b"],
        &["show", "--end-of-options", "a:b", "a"],
        &["show", "--end-of-options"],
        &["show", "--end-of-options", "a@{10:00}"],
        &["show", "--end-of-options", "a^{/b: c}"],
        &["show", "--end-of-options", "a:b..a"],
        &["show", "--end-of-options", ":!b"],
        &["show", "--all", "--end-of-options", "a:b"],
        &["show", "--since", "10:00"],
        &["status", "-bv"],
        &["status", "--verb"],
        &["diff", "--cached", "--name-only", "-w"],
        &["log", "-p"],
        &["log", "--binary"],
        &["log", "--name-only", "-Stext"],
        &["status", "-v"],
        &["log", "-L1,2:a"],
        &["blame", "a"],
        &["cat-file", "--textconv", "a:b"],
        &["diff", "--numstat", "main", "--", "a", "b"],
        &[
            "diff",
            "--numstat",
            "-z",
            "--end-of-options",
            "a",
            "--",
            "c",
            "d",
        ],
        &["describe", "--dirty"],
        &["describe", "--broken=x"],
        &["remote", "prune", "origin"],
        &["worktree", "add", "list"],
        &["stash", "push"],
        &["stash"],
        &["symbolic-ref", "HEAD", "refs/heads/main"],
        &["symbolic-ref", "-d", "HEAD"],
        &["symbolic-ref", "-qd", "refs/heads/a"],
        &["update-ref", "refs/heads/a", "main"],
        &["my-alias"],
        &["--unknown-option", "status"],
        &[],
    ] {
        assert!(!leaves_nothing(args), "{args:?}");
    }
    // What is traced for its hooks can never be one that runs none.
    assert!(HOOKED.iter().all(|sub| !reads::READS.contains(sub)));
}

/// What makes `diff` with the working tree different: Git runs a hook for it.
#[test]
fn a_diff_with_a_touched_file_runs_a_hook_unless_it_leaves_the_index_alone() -> std::io::Result<()>
{
    let dir = std::env::temp_dir().join(format!("gitcraft-diff-hook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("hooks"))?;
    let git = |locks: &str, args: &[&str]| {
        let hooks = format!("core.hooksPath={}", dir.join("hooks").display());
        let out = std::process::Command::new("git")
            .args(["-c", &hooks, "-c", "user.name=a", "-c", "user.email=a@b"])
            .args(["-c", "commit.gpgSign=false"])
            .args(args)
            .current_dir(&dir)
            .env("GIT_OPTIONAL_LOCKS", locks)
            .output()?;
        assert!(out.status.success(), "{args:?}: {out:?}");
        Ok::<_, std::io::Error>(())
    };
    git("0", &["init", "-q"])?;
    std::fs::write(dir.join("a"), "a\n")?;
    git("0", &["add", "a"])?;
    git("0", &["commit", "-q", "-m", "a"])?;
    git("0", &["commit", "-q", "--allow-empty", "-m", "b"])?;
    let hook = dir.join("hooks/post-index-change");
    std::fs::write(&hook, "#!/bin/sh\n: > ran\n")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))?;
    }
    let touched = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let file = std::fs::File::options().write(true).open(dir.join("a"))?;
    file.set_modified(touched)?;
    for args in [
        &["diff", "--cached", "--no-textconv"][..],
        &[
            "diff",
            "--numstat",
            "--end-of-options",
            "HEAD~",
            "HEAD",
            "--",
        ],
        &["status", "--porcelain"],
        &["describe", "--always"],
    ] {
        assert!(leaves_nothing(args), "{args:?}");
        git("0", args)?;
        assert!(!dir.join("ran").exists(), "{args:?} ran a hook");
    }
    // Some versions of Git run it without the optional locks too, all of them do with these.
    assert!(!leaves_nothing(&["diff"]));
    git("1", &["diff"])?;
    assert!(dir.join("ran").exists());
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}
