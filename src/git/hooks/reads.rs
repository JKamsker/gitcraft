//! Which git commands start nothing that outlives them.

/// The subcommands that run no hook of their own (`config` may write, the others only read),
/// but for [`may_convert`]. What they may start (an external diff, the file system monitor's
/// query) they wait for. `diff` is not one of them, see [`index_is_left_alone`].
pub(super) const READS: [&str; 27] = [
    "blame",
    "cat-file",
    "check-attr",
    "check-ignore",
    "check-ref-format",
    "cherry",
    "config",
    "count-objects",
    "describe",
    "diff-files",
    "diff-index",
    "diff-tree",
    "for-each-ref",
    "grep",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "merge-tree",
    "name-rev",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "show-ref",
    "status",
    "var",
];

/// Whether the git command `args` starts nothing that outlives it, for
/// [`crate::processes::Options::leaves_nothing`]. Anything not known to is `false`.
pub(in crate::git) fn leaves_nothing(args: &[&str]) -> bool {
    let command = crate::git::command::after_options(args);
    let reads = match command {
        ["remote"]
        | ["remote", "-v"]
        | ["remote", "get-url", ..]
        | ["worktree" | "stash", "list", ..] => true,
        // With a second name it writes the first.
        ["symbolic-ref", rest @ ..] => {
            let (options, names): (Vec<&str>, Vec<&str>) =
                rest.iter().partition(|a| a.starts_with('-'));
            names.len() == 1
                && options
                    .iter()
                    .all(|o| ["-q", "--quiet", "--short"].contains(o))
        }
        ["diff", rest @ ..] => index_is_left_alone(rest),
        ["describe", rest @ ..] => !rest
            .iter()
            .any(|a| a.starts_with("--dirty") || a.starts_with("--broken")),
        [sub, ..] => READS.contains(sub),
        [] => false,
    };
    reads && !may_convert(command)
}

/// What comes before the paths.
fn options<'a>(rest: &'a [&'a str]) -> impl Iterator<Item = &'a str> + Clone {
    rest.iter().copied().take_while(|a| *a != "--")
}

/// Whether the `git diff` with these arguments never compares with the working tree. One that
/// does writes the index again when a file was only touched, whatever `GIT_OPTIONAL_LOCKS`
/// says, and that runs the `post-index-change` hook.
fn index_is_left_alone(rest: &[&str]) -> bool {
    let two_revisions = options(rest)
        .skip_while(|a| *a != crate::git::END_OPTS)
        .skip(1)
        .count()
        == 2;
    two_revisions || options(rest).any(|a| matches!(a, "--cached" | "--staged" | "--no-index"))
}

/// Whether `command` may show a file through a textconv driver. With `cachetextconv` Git keeps
/// what the driver made of it in a note, and that runs the `reference-transaction` hook.
fn may_convert(command: &[&str]) -> bool {
    let [sub, rest @ ..] = command else {
        return false;
    };
    let has = |wanted: &[&str]| options(rest).any(|a| wanted.contains(&a));
    if has(&["--textconv"]) {
        return true;
    }
    if has(&["--no-textconv"]) {
        return false;
    }
    // They print patches, or search in what one would show. Checked by how an option begins,
    // because most of them can have a value attached.
    let patch = [
        "-p",
        "-u",
        "-U",
        "-c",
        "--cc",
        "--dd",
        "--patch",
        "--unified",
    ];
    let more = ["--binary", "--remerge-diff", "-L", "-S", "-G"];
    let begins = |with: &[&str]| options(rest).any(|a| with.iter().any(|o| a.starts_with(o)));
    let shown = begins(&patch) || begins(&more);
    let list = has(&[
        "--name-only",
        "--name-status",
        "--numstat",
        "--raw",
        "--no-patch",
        "-s",
    ]);
    // To leave out files that differ in blanks only, a list has to compare their lines.
    let compared = begins(&["-w", "-b", "--ignore-"]);
    match *sub {
        "blame" => true,
        "diff" => shown || compared || !list,
        "show" => {
            // Only files, in the one form that leaves no doubt: an option can name commits
            // (`--all`) or take a value that looks like a file (`--since 10:00`).
            let files = match rest {
                [crate::git::END_OPTS, files @ ..] => {
                    !files.is_empty() && files.iter().all(|a| names_a_file(a))
                }
                _ => false,
            };
            !files && (shown || compared || !list)
        }
        "log" | "stash" => shown || (compared && list),
        // `-bv` has the option too, and Git takes `--verb` for `--verbose`.
        "status" => options(rest).any(|a| {
            a.starts_with("--v") || (!a.starts_with("--") && a.starts_with('-') && a.contains('v'))
        }),
        _ => false,
    }
}

/// Whether `git show` prints this as it is: `<revision>:<path>` or `:<stage>:<path>`. A commit
/// can have a colon too (`:/<text>`, `main@{10:00}`, `^{/a: b}`), as can a range and a pathspec
/// (`:!a`).
fn names_a_file(arg: &str) -> bool {
    let revision = arg.split(':').next().unwrap_or_default();
    let staged = ["0", "1", "2", "3"].iter().any(|stage| {
        arg.strip_prefix(':')
            .and_then(|a| a.strip_prefix(stage))
            .is_some_and(|a| a.starts_with(':'))
    });
    let odd = ["{", "..", ":/"].iter().any(|part| arg.contains(part));
    arg.contains(':') && !odd && (!revision.is_empty() || staged)
}
