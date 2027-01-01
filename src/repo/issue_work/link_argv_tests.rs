//! The exact argv starting work on an issue and writing its link save (#193). The expectations
//! were taken from the producers before they built typed steps, so building them typed changes
//! no byte of a plan.
use super::*;
use crate::repo::ops;

/// The `TRY` marker, spelled out so the pins do not follow a change of the constant.
const TRY: &str = "\0try";

fn link() -> IssueLink {
    IssueLink {
        tracker: None,
        number: 7,
        title: "Fix \0expect".into(),
        url: "https://example.invalid/7".into(),
        criteria: "- [ ] passes".into(),
        kept: Kept::Tasks,
        read: "2026-12-11".into(),
    }
}

/// The steps writing [`link`] to `branch`.
fn written(branch: &str) -> Vec<Vec<String>> {
    let key = |k: &str| format!("branch.{branch}.{k}");
    let set = |k: &str, value: &str| vec!["config".to_owned(), key(k), value.to_owned()];
    vec![
        set("gitcraft-issue", "7"),
        set("gitcraft-issue-title", "Fix \0expect"),
        set("gitcraft-issue-url", "https://example.invalid/7"),
        set("gitcraft-issue-criteria", "- [ ] passes"),
        set("gitcraft-issue-kept", "tasks"),
        set("gitcraft-issue-read", "2026-12-11"),
        set("gitcraft-issue-source", ""),
    ]
}

fn start(place: Place, source: Source, fetch: bool) -> Start {
    Start {
        branch: "7-fix".into(),
        source,
        place,
        fetch: fetch.then(|| ("origin".into(), "dev".into())),
    }
}

#[test]
fn writing_a_link_saves_the_same_argv() {
    assert_eq!(write_ops("-x", &link()), written("-x"));
}

#[test]
fn starting_here_saves_the_same_argv() {
    let from = "refs/remotes/origin/dev";
    let cases: [(Source, &[&[&str]]); 3] = [
        (
            Source::New { from: from.into() },
            &[&[
                "checkout",
                "--no-overwrite-ignore",
                "-b",
                "7-fix",
                "--no-track",
                from,
                "--",
            ]],
        ),
        (
            Source::Track { from: from.into() },
            &[&[
                "checkout",
                "--no-overwrite-ignore",
                "-b",
                "7-fix",
                "--track",
                from,
                "--",
            ]],
        ),
        (
            Source::Exists,
            &[
                &["worktree", "prune"],
                &["checkout", "--no-overwrite-ignore", "7-fix", "--"],
            ],
        ),
    ];
    for (source, steps) in cases {
        let mut expected = ops(steps);
        expected.extend(written("7-fix"));
        assert_eq!(
            start_ops(&start(Place::Here, source, false), &link()),
            expected
        );
    }
}

#[test]
fn starting_in_a_worktree_saves_the_same_argv() {
    let from = "c1";
    let place = || Place::NewWorktree("/w t".into());
    let cases: [(Place, Source, &[&[&str]]); 3] = [
        (
            place(),
            Source::New { from: from.into() },
            &[
                &["worktree", "prune"],
                &[
                    "worktree",
                    "add",
                    "--no-track",
                    "-b",
                    "7-fix",
                    "--",
                    "/w t",
                    from,
                ],
            ],
        ),
        (
            place(),
            Source::Exists,
            &[
                &["worktree", "prune"],
                &["worktree", "add", "--", "/w t", "7-fix"],
            ],
        ),
        (Place::Worktree, Source::Exists, &[&["worktree", "prune"]]),
    ];
    for (place, source, steps) in cases {
        let mut expected = ops(steps);
        expected.extend(written("7-fix"));
        assert_eq!(start_ops(&start(place, source, false), &link()), expected);
    }
}

#[test]
fn starting_from_a_fetched_base_saves_the_same_argv() {
    let from = "refs/remotes/origin/dev";
    let steps = start_ops(
        &start(Place::Here, Source::New { from: from.into() }, true),
        &link(),
    );
    // The note is the status line's, in the language shown: it names what it starts from.
    let note = steps.first().and_then(|step| step.get(1)).cloned();
    assert!(
        note.as_ref().is_some_and(|n| n.contains("origin/dev")),
        "{note:?}"
    );
    let mut expected = vec![
        [TRY, note.as_deref().unwrap_or(""), "fetch", "origin", "dev"]
            .map(str::to_owned)
            .to_vec(),
    ];
    expected.extend(ops(&[&[
        "checkout",
        "--no-overwrite-ignore",
        "-b",
        "7-fix",
        "--no-track",
        from,
        "--",
    ]]));
    expected.extend(written("7-fix"));
    assert_eq!(steps, expected);
}

/// Every step these plans save reads back as the step it was built as: the fetch as a tried
/// step, every other step as Git, also with values that look like markers.
#[test]
fn every_saved_step_reads_back_as_the_step_it_was_built_from() {
    use crate::repo::operations::read_back;
    let start = start(Place::Here, Source::Exists, true);
    let mut expected = vec!["git".to_owned(), "try fetch origin dev".to_owned()];
    expected.extend(std::iter::repeat_n("git".to_owned(), 8));
    assert_eq!(read_back(&start_ops(&start, &link())), expected);
    assert_eq!(read_back(&write_ops("-x", &link())), ["git"; 7]);
}
