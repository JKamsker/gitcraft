//! _Check out locally…_ from start to finish: from the review's button through a real clone to
//! the pull request's files in a folder. Each test runs in a process of its own, whose git and
//! `gh` reach a GitHub made of folders (see [`forge`]).
#![cfg(unix)]

mod forge;
mod window;

use std::path::{Path, PathBuf};

use forge::{FORK, GitHub, OWN, Proposed, git};
use window::{Window, check_out, click, cloned, page, press, repository, shows, until, window};

type Done = Result<(), Box<dyn std::error::Error>>;

const ROOT: &str = "GITCRAFT_CHECKING_OUT";

/// Runs `test` (the one named `name`) in a process that reaches only the GitHub made for it,
/// which has `proposed`.
fn on_github(name: &str, proposed: &[Proposed], test: fn(&GitHub, &mut Window) -> Done) -> Done {
    if let Some(root) = std::env::var_os(ROOT) {
        let github = GitHub::set_up(Path::new(&root), proposed)?;
        let _online = crate::network::test_pause::set(None);
        return test(&github, &mut window());
    }
    let folder = tempfile::tempdir()?;
    let root = folder.path().canonicalize()?;
    let github = GitHub { root: root.clone() };
    let mut again = std::process::Command::new(std::env::current_exe()?);
    // Git settings of whoever runs the tests may send GitHub's addresses elsewhere.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_CONFIG") {
            again.env_remove(name);
        }
    }
    let path = module_path!();
    let module = path.split_once("::").map_or(path, |(_, rest)| rest);
    let out = again
        .args(["--exact", &format!("{module}::{name}"), "--nocapture"])
        .envs(github.environment()?)
        .env(ROOT, &root)
        .output()?;
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{said}\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        github.log()
    );
    Ok(())
}

/// A clone of `address` in the home folder, which gitcraft had open before.
fn earlier_clone(
    github: &GitHub,
    window: &mut Window,
    address: &str,
    options: &[&str],
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = github.root.join("home");
    let args = [&["clone", "-q"][..], options, &[address, "r"]].concat();
    git(&home, &args)?;
    window.state_mut().recent.push(home.join("r"));
    Ok(home.join("r"))
}

/// Opens the page's pull request in a worktree, which gets the branch `name`.
fn in_worktree(window: &mut Window, clone: &Path, pr: &Proposed, name: &str) -> Done {
    click(window, "Open in worktree");
    let folder = clone.with_extension("wt").join(name);
    let here = format!("branch {name}, checked out");
    until(window, "worktree of it", |w| {
        repository(w).is_some_and(|open| open == folder) && shows(w, &here)
    });
    assert!(folder.join(pr.file()).exists());
    assert_eq!(git(&folder, &["status", "--porcelain"])?, "");
    assert_eq!(git(clone, &["branch", "--show-current"])?, "main");
    Ok(())
}

/// The list's menu item that checks `pr` out in the clone itself.
fn from_the_list(window: &mut Window, clone: &Path, pr: &Proposed) {
    let ctx = window.ctx.clone();
    window.state_mut().open_root(clone.to_owned(), &ctx);
    let row = format!(
        "pull request {}, {}, ada, {}",
        pr.number,
        pr.title(),
        pr.branch
    );
    press(window, &row, true);
    click(window, &format!("Check out {}", pr.branch));
    until(window, "file of it", |_| clone.join(pr.file()).exists());
}

#[test]
fn a_fork_s_pull_request_is_cloned_and_opened_in_a_worktree() -> Done {
    let name = "a_fork_s_pull_request_is_cloned_and_opened_in_a_worktree";
    on_github(name, &[FORK, OWN], |github, window| {
        cloned(window, &FORK);
        let clone = github.root.join("home/r");
        assert_eq!(repository(window), Some(clone.clone()));
        in_worktree(window, &clone, &FORK, "two")
    })
}

#[test]
fn a_branch_of_the_repository_is_cloned_and_followed_in_its_worktree() -> Done {
    let name = "a_branch_of_the_repository_is_cloned_and_followed_in_its_worktree";
    on_github(name, &[FORK, OWN], |github, window| {
        cloned(window, &OWN);
        let clone = github.root.join("home/r");
        in_worktree(window, &clone, &OWN, "feature/own")?;
        let follows = git(&clone, &["rev-parse", "--abbrev-ref", "feature/own@{u}"])?;
        assert_eq!(follows, "origin/feature/own");
        Ok(())
    })
}

#[test]
fn a_deleted_fork_s_pull_request_still_opens_in_a_worktree() -> Done {
    let name = "a_deleted_fork_s_pull_request_still_opens_in_a_worktree";
    on_github(
        name,
        &[Proposed { from: None, ..FORK }],
        |github, window| {
            cloned(window, &FORK);
            in_worktree(window, &github.root.join("home/r"), &FORK, "two")
        },
    )
}

/// Right after the clone, while the repository may still be being read: the fork's remote
/// showing up in that read doesn't stop the checkout that adds it.
#[test]
fn a_fork_cloned_over_ssh_is_checked_out_to_push_to_it() -> Done {
    let name = "a_fork_cloned_over_ssh_is_checked_out_to_push_to_it";
    on_github(name, &[FORK, OWN], |github, window| {
        check_out(window, "o/r", &FORK);
        click(window, "SSH");
        click(window, "Clone");
        page(window, &FORK);
        click(window, "Check out to push to ada");
        let clone = github.root.join("home/r");
        let noted = ["for-each-ref", "--format=%(subject)", "refs/gitcraft"];
        let done = |_: &Window| git(&clone, &noted).is_ok_and(|all| all.contains("to push to"));
        until(window, "end of the checkout", done);
        let notes = git(&clone, &noted)?;
        assert!(!notes.contains("stopped partway"), "{notes}");
        assert_eq!(git(&clone, &["branch", "--show-current"])?, "two");
        assert_eq!(git(&clone, &["config", "branch.two.pushRemote"])?, "ada");
        let fork = git(&clone, &["remote", "get-url", "ada"])?;
        assert_eq!(fork, "git@github.com:ada/r.git");
        assert!(!github.log().contains("\nhttps "), "{}", github.log());
        Ok(())
    })
}

#[test]
fn a_clone_there_already_is_opened_and_a_taken_branch_name_left_alone() -> Done {
    let name = "a_clone_there_already_is_opened_and_a_taken_branch_name_left_alone";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "https://github.com/o/r.git", &[])?;
        git(&clone, &["branch", "two", "main"])?;
        check_out(window, "o/r", &FORK);
        page(window, &FORK);
        assert_eq!(repository(window), Some(clone.clone()));
        in_worktree(window, &clone, &FORK, "pr-7")?;
        let (two, main) = (["rev-parse", "two"], ["rev-parse", "main"]);
        assert_eq!(git(&clone, &two)?, git(&clone, &main)?);
        Ok(())
    })
}

#[test]
fn the_user_s_own_fork_with_the_repository_as_upstream_is_used() -> Done {
    let name = "the_user_s_own_fork_with_the_repository_as_upstream_is_used";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "git@github.com:ada/r.git", &[])?;
        let upstream = "https://github.com/o/r";
        git(&clone, &["remote", "add", "upstream", upstream])?;
        check_out(window, "o/r", &OWN);
        page(window, &OWN);
        in_worktree(window, &clone, &OWN, "feature/own")
    })
}

#[test]
fn a_clone_without_file_contents_gets_those_of_the_worktree() -> Done {
    let name = "a_clone_without_file_contents_gets_those_of_the_worktree";
    on_github(name, &[FORK, OWN], |github, window| {
        let options = ["--filter=blob:none"];
        let clone = earlier_clone(github, window, "https://github.com/o/r.git", &options)?;
        check_out(window, "o/r", &FORK);
        page(window, &FORK);
        in_worktree(window, &clone, &FORK, "two")
    })
}

/// The pull request branched off before the history the clone has: more of it is fetched.
#[test]
fn a_clone_of_the_last_commit_shows_only_what_the_pull_request_changes() -> Done {
    let name = "a_clone_of_the_last_commit_shows_only_what_the_pull_request_changes";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "https://github.com/o/r.git", &["--depth=1"])?;
        check_out(window, "o/r", &FORK);
        page(window, &FORK);
        assert!(!shows(window, "readme.txt"));
        in_worktree(window, &clone, &FORK, "two")
    })
}

#[test]
fn the_clone_of_a_renamed_repository_says_what_to_change() -> Done {
    let name = "the_clone_of_a_renamed_repository_says_what_to_change";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "https://github.com/o/old.git", &[])?;
        check_out(window, "o/old", &FORK);
        let why = "The pull request is in o/r, but the remote here is o/old";
        until(window, "reason", |w| shows(w, why));
        assert_eq!(repository(window), Some(clone));
        Ok(())
    })
}

#[test]
fn the_list_checks_out_a_fork_s_commit_it_has_yet_to_fetch() -> Done {
    let name = "the_list_checks_out_a_fork_s_commit_it_has_yet_to_fetch";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "https://github.com/o/r.git", &[])?;
        from_the_list(window, &clone, &FORK);
        until(window, "detached HEAD", |w| shows(w, "detached HEAD"));
        Ok(())
    })
}

/// Such a clone follows only the default branch.
#[test]
fn the_list_checks_out_a_branch_a_clone_of_one_branch_lacks() -> Done {
    let name = "the_list_checks_out_a_branch_a_clone_of_one_branch_lacks";
    on_github(name, &[FORK, OWN], |github, window| {
        let clone = earlier_clone(github, window, "https://github.com/o/r.git", &["--depth=1"])?;
        from_the_list(window, &clone, &OWN);
        let here = "branch feature/own, checked out";
        until(window, "branch", |w| shows(w, here));
        let pulls_from = ["config", "branch.feature/own.merge"];
        assert_eq!(git(&clone, &pulls_from)?, "refs/heads/feature/own");
        assert!(!shows(window, "branch grafted"));
        Ok(())
    })
}
