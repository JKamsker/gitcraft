use super::*;

fn branch(name: &str) -> Branch {
    Branch {
        name: name.to_owned(),
        target: String::new(),
        is_head: false,
        upstream: String::new(),
        track: String::new(),
    }
}

fn worktree(branch: &str) -> Worktree {
    Worktree {
        branch: Some(branch.to_owned()),
        ..Default::default()
    }
}

/// `main` (checked out), `free` and `feat/x` here; `origin` has `main`, `free` and `topic`,
/// `my/fork` has `feat/x` and `wip`.
fn fixture() -> (Refs, Vec<Worktree>, Vec<Remote>) {
    let refs = Refs {
        local: vec![branch("main"), branch("free"), branch("feat/x")],
        remotes: vec![
            (
                "origin".to_owned(),
                vec![
                    branch("origin/main"),
                    branch("origin/free"),
                    branch("origin/topic"),
                ],
            ),
            (
                "my/fork".to_owned(),
                vec![branch("my/fork/feat/x"), branch("my/fork/wip")],
            ),
        ],
        ..Default::default()
    };
    let remotes = ["origin", "my/fork"]
        .map(|name| Remote {
            name: name.to_owned(),
            url: String::new(),
        })
        .to_vec();
    (refs, vec![worktree("main"), worktree("feat/x")], remotes)
}

#[test]
fn a_remote_branch_becomes_a_new_local_one_tracking_it() {
    let (refs, worktrees, remotes) = fixture();
    let branches = Branches::new(&refs, &worktrees, &remotes);
    assert_eq!(
        branches.resolve("origin/topic"),
        Checkout::Track {
            local: "topic".to_owned(),
            remote: "origin/topic".to_owned()
        }
    );
    assert_eq!(
        branches.resolve(" my/fork/wip "),
        Checkout::Track {
            local: "wip".to_owned(),
            remote: "my/fork/wip".to_owned()
        }
    );
    assert_eq!(branches.local_name("origin/topic"), "topic");
}

#[test]
fn a_remote_branch_with_a_local_one_of_its_name_is_that_local_branch() {
    let (refs, worktrees, remotes) = fixture();
    let branches = Branches::new(&refs, &worktrees, &remotes);
    assert_eq!(
        branches.resolve("origin/free"),
        Checkout::Local("free".to_owned())
    );
    assert_eq!(
        branches.resolve("origin/main"),
        Checkout::Busy("main".to_owned())
    );
    assert_eq!(
        branches.resolve("my/fork/feat/x"),
        Checkout::Busy("feat/x".to_owned())
    );
    assert_eq!(branches.resolve("free"), Checkout::Local("free".to_owned()));
    assert_eq!(branches.resolve("nope"), Checkout::Unknown);
}

#[test]
fn choices_skip_busy_branches_and_remote_ones_with_a_local_branch() {
    let (refs, worktrees, remotes) = fixture();
    let branches = Branches::new(&refs, &worktrees, &remotes);
    let names: Vec<(&str, bool)> = branches
        .choices()
        .iter()
        .map(|c| (c.name, c.remote))
        .collect();
    assert_eq!(
        names,
        [
            ("free", false),
            ("origin/topic", true),
            ("my/fork/wip", true)
        ]
    );
}

#[test]
fn matches_rank_prefixes_before_parts_before_substrings() {
    let choices = ["retopic", "origin/topic", "topical", "main"].map(|name| Choice {
        name,
        remote: false,
    });
    let names = |query| -> Vec<&str> {
        matches(&choices, query)
            .into_iter()
            .map(|c| c.name)
            .collect()
    };
    assert_eq!(names("TOP"), ["topical", "origin/topic", "retopic"]);
    assert_eq!(names(""), ["retopic", "origin/topic", "topical", "main"]);
    // A name picked already lists every choice, to pick another.
    assert_eq!(
        names("main"),
        ["retopic", "origin/topic", "topical", "main"]
    );
    assert!(names("zzz").is_empty());
}
