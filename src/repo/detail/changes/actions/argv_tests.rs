//! The exact argv staging, unstaging and discarding from the changes list save (#193). The
//! expectations were taken from the producers before they built typed steps, so building them
//! typed changes no byte of a plan.
use super::*;

fn file(path: &str, area: Area) -> StatusFile {
    StatusFile {
        path: path.to_owned(),
        old_path: None,
        code: 'M',
        area,
    }
}

/// What a stage action runs.
fn staged(action: Action) -> Result<(String, Vec<Vec<String>>, Refresh), String> {
    match action {
        Action::Ops {
            label,
            ops,
            refresh,
        } => Ok((label, ops, refresh)),
        _ => Err("a plain operation expected".into()),
    }
}

#[test]
fn staging_and_unstaging_from_the_list_saves_the_same_argv() -> Result<(), String> {
    let add = ["--literal-pathspecs", "add", "--", "a/[ab].txt"];
    assert_eq!(
        staged(stage_action("Stage", vec![add.to_vec()]))?,
        ("Stage".to_owned(), ops(&[&add]), Refresh::Status)
    );
    assert_eq!(
        staged(stage_action("Stage all", vec![vec!["add", "-A"]]))?.1,
        ops(&[&["add", "-A"]])
    );
    // Before the first commit, then after it.
    assert_eq!(
        staged(stage_action("Unstage all", vec![unstage_all_args("")]))?.1,
        ops(&[&[
            "--literal-pathspecs",
            "rm",
            "--cached",
            "-r",
            "-q",
            "--",
            "."
        ]])
    );
    assert_eq!(
        staged(stage_action("Unstage all", vec![unstage_all_args("h1")]))?.1,
        ops(&[&["--literal-pathspecs", "reset", "-q", "--", "."]])
    );
    // Several steps keep their order, and an operand that looks like a marker stays one.
    let steps = vec![vec!["add", "--", "\0expect"], vec!["add", "-A"]];
    assert_eq!(
        staged(stage_action("Stage", steps))?.1,
        ops(&[&["add", "--", "\0expect"], &["add", "-A"]])
    );
    Ok(())
}

#[test]
fn discarding_a_file_saves_the_same_argv() -> Result<(), String> {
    let cases = [
        (
            file("new [x].txt", Area::Untracked),
            ops(&[&[
                "--literal-pathspecs",
                "clean",
                "-f",
                "-q",
                "--",
                "new [x].txt",
            ]]),
        ),
        (
            file("a/*.rs", Area::Unstaged),
            ops(&[&["restore", "--", ":(literal)a/*.rs"]]),
        ),
        (
            file("-x", Area::Conflicted),
            ops(&[&["restore", "--", ":(literal)-x"]]),
        ),
    ];
    for (f, expected) in cases {
        assert_eq!(discard_steps(&f), expected);
        let Dialog::Confirm { ops: steps, .. } = discard_dialog(&f) else {
            return Err("discarding asks first".into());
        };
        assert_eq!(steps, expected);
    }
    Ok(())
}
