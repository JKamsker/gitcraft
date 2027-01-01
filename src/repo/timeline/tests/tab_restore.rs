/// Staging right after a commit, before its read is in, doesn't leave undo waiting for good.
#[test]
fn staging_after_an_operation_does_not_hold_undo_back() {
    use crate::repo::Refresh;
    let dir = repo("stage-after");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    let _ = std::fs::write(dir.join("a.txt"), "a");
    tab.commit_editor.type_summary("first");
    tab.apply(Action::Commit, &ctx);
    assert!(wait(&mut tab, &ctx, |t| t.busy_op.is_none()));
    let _ = std::fs::write(dir.join("b.txt"), "b");
    tab.apply(
        Action::Ops {
            label: "Stage".to_owned(),
            ops: crate::repo::ops(&[&["add", "b.txt"]]),
            refresh: Refresh::Status,
        },
        &ctx,
    );
    let settles = wait(&mut tab, &ctx, settled);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(settles, "{:?}", tab.timeline.awaiting);
    assert_eq!(tab.timeline.entries.len(), 1);
}

#[test]
fn review22_restore_plan_can_checkout_feat_then_reset_to_f1()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = repo("review22-checkout-reset");
    let main = git::head(&dir);
    git_ok(&dir, &["checkout", "-q", "-b", "feat"]);
    git_ok(&dir, &["commit", "-q", "--allow-empty", "-m", "F1"]);
    let target = super::RefState::of(&git::refs(&dir)?);
    let f1 = git::head(&dir);
    git_ok(&dir, &["commit", "-q", "--allow-empty", "-m", "F2"]);
    let f2 = git::head(&dir);
    git_ok(&dir, &["checkout", "-q", "main"]);
    let now = super::RefState::of(&git::refs(&dir)?);
    let steps = snapshot::restore_steps(&now, &target, &[])?;
    assert!(steps.iter().any(|s| s == &["checkout", "--no-overwrite-ignore", "feat", "--"]));
    assert!(steps.iter().any(|s| s == &["reset", "--keep", f1.as_str()]));
    assert_eq!(git::resolve(&dir, "feat")?, f2);
    let result =
        crate::repo::operations::run_steps(&dir, &steps, crate::repo::OpKind::plain(), None).0;
    assert!(result.is_ok(), "actual timeline restore failed: {result:?}");
    assert_eq!(git_ok(&dir, &["branch", "--show-current"]), "feat");
    assert_eq!(git::head(&dir), f1);
    assert_eq!(git::resolve(&dir, "main")?, main);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

/// Going to where another branch was checked out keeps an ignored file that branch has.
#[test]
fn a_jump_to_another_branch_keeps_an_ignored_file() -> Result<(), Box<dyn std::error::Error>> {
    let dir = repo("jump-ignored");
    std::fs::write(dir.join("local.ini"), "theirs")?;
    git_ok(&dir, &["add", "."]);
    git_ok(&dir, &["commit", "-q", "-m", "tracked"]);
    let target = super::RefState::of(&git::refs(&dir)?);
    git_ok(&dir, &["checkout", "-q", "-b", "feat"]);
    git_ok(&dir, &["rm", "-q", "local.ini"]);
    std::fs::write(dir.join(".gitignore"), "local.ini")?;
    git_ok(&dir, &["add", "."]);
    git_ok(&dir, &["commit", "-q", "-m", "ignored"]);
    std::fs::write(dir.join("local.ini"), "mine")?;
    let now = super::RefState::of(&git::refs(&dir)?);
    let steps = snapshot::restore_steps(&now, &target, &[])?;
    let result =
        crate::repo::operations::run_steps(&dir, &steps, crate::repo::OpKind::plain(), None).0;
    let kept = std::fs::read_to_string(dir.join("local.ini"))?;
    let branches = git_ok(&dir, &["branch", "--format=%(refname:short)"]);
    std::fs::remove_dir_all(dir)?;
    assert!(result.is_err(), "{result:?}");
    assert_eq!(kept, "mine");
    assert_eq!(branches, "feat\nmain");
    Ok(())
}

/// The branch made at an old tip got a commit since (in the terminal): undoing making it would
/// lose that.
#[test]
fn undoing_a_branch_at_an_old_tip_keeps_commits_made_on_it() {
    let dir = repo("old-tip-since");
    let ctx = egui::Context::default();
    let mut tab = open(&dir, &ctx);
    let base = git::head(&dir);
    tab.branch_at_old_tip("main", &base, &ctx);
    assert!(wait(&mut tab, &ctx, settled));
    let name = format!("main-was-{}", crate::repo::short(&base));
    let undo = tab.timeline.current_entry().and_then(|e| e.undo.clone());
    let undo = undo.map(|u| u.undo).unwrap_or_default();
    let tree = git_ok(&dir, &["rev-parse", "HEAD^{tree}"]);
    let since = git_ok(&dir, &["commit-tree", "-p", "HEAD", "-m", "since", &tree]);
    git_ok(&dir, &["update-ref", &format!("refs/heads/{name}"), &since]);
    let run = || {
        crate::repo::operations::run_steps(&dir, &undo, crate::repo::OpKind::plain(), None).0
    };
    let refused = run();
    let at = git::resolve(&dir, &format!("refs/heads/{name}"));
    git_ok(&dir, &["update-ref", &format!("refs/heads/{name}"), &base]);
    let undone = run();
    let left = git::resolve(&dir, &format!("refs/heads/{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(refused.is_err(), "{undo:?}");
    assert_eq!(at, Ok(since));
    assert!(undone.is_ok(), "{undone:?}");
    assert!(left.is_err());
}
