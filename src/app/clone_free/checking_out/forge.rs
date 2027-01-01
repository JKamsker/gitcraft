//! A GitHub on this machine's disk: bare repositories that git clones and fetches by their real
//! addresses (`https://github.com/…`, `git@github.com:…`), and a `gh` that answers about them.
//! Only the transport is replaced; what gitcraft runs is what it always runs.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// Serves `https://github.com/<path>` from `$GITHUB/<path>`.
const HTTPS: &str = r#"#!/bin/sh
echo "https $2" >> "$GITHUB/log"
while read -r line; do case "$line" in
capabilities) printf 'connect\n\n';;
'connect git-upload-pack') printf '\n'
  unset GIT_DIR GIT_WORK_TREE
  exec git-upload-pack "$GITHUB/${2#https://github.com/}";;
*) exit 1;;
esac; done
"#;

/// Serves `git@github.com:<path>` from `$GITHUB/<path>`: git's last argument is the command.
const SSH: &str = r#"#!/bin/sh
for command; do :; done
echo "ssh $command" >> "$GITHUB/log"
unset GIT_DIR GIT_WORK_TREE
cd "$GITHUB" && eval "$command"
"#;

const GH: &str = r#"#!/bin/sh
echo "gh $*" >> "$GITHUB/log"
reply() { test -f "$GITHUB/gh/$1" && cat "$GITHUB/gh/$1" && exit 0; }
case "$1 $2" in
'auth token') printf fixture-token; exit 0;;
'auth status') exit 0;;
'pr view') reply "view-$3";;
'pr list') reply forks;;
'api graphql') asked=$(cat)
  case "$asked $*" in *'pullRequests(states: OPEN'*) reply list;; esac
  n=$(printf '%s %s' "$asked" "$*" | sed -n 's/.*number[":=]*\([0-9][0-9]*\).*/\1/p' | head -n 1)
  reply "threads-$n";;
esac
for arg; do case "$arg" in
repos/o/*/pulls/*/files*) printf 'HTTP/2.0 200 OK\r\n\r\n[]'; exit 0;;
repos/o/*/pulls/*) reply "overview-${arg##*/}";;
repos/o/*/pulls[?]*) printf '[]'; exit 0;;
esac; done
printf 'HTTP/2.0 404 Not Found\r\n\r\n{"message":"Not Found"}'
exit 1
"#;

type Done<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// A pull request into `main` of `o/r`, whose branch adds one file named after it.
pub(super) struct Proposed {
    pub number: u64,
    /// `o/r` itself, or a fork of it; `None` once the fork was deleted.
    pub from: Option<&'static str>,
    pub branch: &'static str,
    pub editable: bool,
    /// How many commits `main` got since it branched off.
    pub behind: usize,
}

/// From a fork, into which the maintainers may push.
pub(super) const FORK: Proposed = Proposed {
    number: 7,
    from: Some("ada/r"),
    branch: "two",
    editable: true,
    behind: 2,
};
/// From a branch of the repository itself.
pub(super) const OWN: Proposed = Proposed {
    number: 8,
    from: Some("o/r"),
    branch: "feature/own",
    editable: false,
    behind: 0,
};

pub(super) struct GitHub {
    pub root: PathBuf,
}

impl GitHub {
    /// What a test's process is started with to be on this GitHub.
    pub(super) fn environment(&self) -> Done<Vec<(&'static str, String)>> {
        let at = |path: &str| self.root.join(path).display().to_string();
        let path = std::env::var("PATH")?;
        Ok(vec![
            ("GITHUB", at("github")),
            ("HOME", at("home")),
            ("XDG_CONFIG_HOME", at("home/.config")),
            ("GIT_CONFIG_GLOBAL", at("home/.gitconfig")),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("GIT_EXEC_PATH", at("git-core")),
            ("GIT_SSH_COMMAND", at("bin/ssh")),
            ("GIT_SSH_VARIANT", "ssh".into()),
            ("PATH", format!("{}:{path}", at("bin"))),
        ])
    }

    /// In the process started with [`Self::environment`]: everything on disk.
    pub(super) fn set_up(root: &Path, pull_requests: &[Proposed]) -> Done<Self> {
        let github = Self {
            root: root.to_owned(),
        };
        for folder in [
            "github/gh",
            "github/o",
            "github/ada",
            "bin",
            "home",
            "git-core",
        ] {
            std::fs::create_dir_all(root.join(folder))?;
        }
        script(&root.join("bin/gh"), GH)?;
        script(&root.join("bin/ssh"), SSH)?;
        // git's own programs, but for how it speaks https.
        let real = Command::new("git")
            .arg("--exec-path")
            .env_remove("GIT_EXEC_PATH")
            .output()?;
        for program in std::fs::read_dir(String::from_utf8(real.stdout)?.trim())? {
            let program = program?;
            if program.file_name() != "git-remote-https" {
                symlink(
                    program.path(),
                    root.join("git-core").join(program.file_name()),
                )?;
            }
        }
        script(&root.join("git-core/git-remote-https"), HTTPS)?;
        std::fs::write(
            root.join("home/.gitconfig"),
            "[user]\n name = t\n email = t@t\n[init]\n defaultBranch = main\n\
             [uploadpack]\n allowAnySHA1InWant = true\n allowFilter = true\n",
        )?;
        let work = root.join("work");
        std::fs::create_dir_all(&work)?;
        git(&work, &["init", "-q"])?;
        for n in 1..=3 {
            std::fs::write(work.join("readme.txt"), format!("{n}\n"))?;
            git(&work, &["add", "-A"])?;
            git(&work, &["commit", "-q", "-m", &format!("main {n}")])?;
        }
        let base = git(&work, &["rev-parse", "HEAD"])?;
        for repository in ["o/r", "ada/r"] {
            let bare = format!("../github/{repository}.git");
            git(&work, &["clone", "-q", "--bare", ".", &bare])?;
        }
        // A name it had before, which still leads to it.
        symlink("r.git", root.join("github/o/old.git"))?;
        let (mut list, mut forks) = (Vec::new(), Vec::new());
        for pr in pull_requests {
            let start = format!("main~{}", pr.behind);
            git(&work, &["checkout", "-q", "-b", pr.branch, &start])?;
            std::fs::write(work.join(pr.file()), format!("{}\n", pr.number))?;
            git(&work, &["add", "-A"])?;
            git(&work, &["commit", "-q", "-m", &pr.title()])?;
            let head = git(&work, &["rev-parse", "HEAD"])?;
            if let Some(from) = pr.from {
                let to = format!("../github/{from}.git");
                git(&work, &["push", "-q", &to, pr.branch])?;
            }
            let pull = format!("HEAD:refs/pull/{}/head", pr.number);
            git(&work, &["push", "-q", "../github/o/r.git", &pull])?;
            github.says(&format!("view-{}", pr.number), &pr.view(&base, &head))?;
            github.says(&format!("threads-{}", pr.number), &pr.threads(&head))?;
            let overview = format!("HTTP/2.0 200 OK\r\n\r\n{}", pr.overview(&base, &head));
            let named = format!("github/gh/overview-{}", pr.number);
            std::fs::write(root.join(named), overview)?;
            list.push(pr.listed(&base, &head));
            forks.push(pr.fork(&head));
        }
        github.says("forks", &Value::Array(forks))?;
        let page = json!({"hasNextPage": false, "endCursor": null});
        let list = json!({"pageInfo": page, "nodes": list});
        github.says(
            "list",
            &json!({"data": {"repository": {"pullRequests": list}}}),
        )?;
        Ok(github)
    }

    fn says(&self, name: &str, answer: &Value) -> Done {
        std::fs::write(self.root.join("github/gh").join(name), answer.to_string())?;
        Ok(())
    }

    /// Everything asked of this GitHub so far, one a line.
    pub(super) fn log(&self) -> String {
        std::fs::read_to_string(self.root.join("github/log")).unwrap_or_default()
    }
}

impl Proposed {
    /// The file it adds.
    pub(super) fn file(&self) -> String {
        format!("added-by-{}.txt", self.number)
    }

    pub(super) fn title(&self) -> String {
        format!("Proposal {}", self.number)
    }

    fn url(&self) -> String {
        format!("https://github.com/o/r/pull/{}", self.number)
    }

    fn crosses(&self) -> bool {
        self.from != Some("o/r")
    }

    fn view(&self, base: &str, head: &str) -> Value {
        json!({
            "number": self.number, "title": self.title(), "body": "", "state": "OPEN",
            "isDraft": false, "author": {"login": "ada"}, "url": self.url(),
            "baseRefName": "main", "baseRefOid": base,
            "headRefName": self.branch, "headRefOid": head,
            "createdAt": "2026-01-02T03:04:05Z", "updatedAt": "2026-01-02T03:04:05Z",
            "additions": 1, "deletions": 0, "changedFiles": 1, "mergeable": "MERGEABLE",
            "mergeStateStatus": "CLEAN", "reviewDecision": "", "labels": [],
            "statusCheckRollup": [], "comments": [], "reviews": [],
            "commits": [{"oid": head, "messageHeadline": self.title(), "authors": []}],
        })
    }

    fn overview(&self, base: &str, head: &str) -> Value {
        let from = self.from.map(|path| json!({"full_name": path}));
        json!({
            "number": self.number, "title": self.title(), "body": "", "state": "open",
            "merged": false, "draft": false, "user": {"login": "ada"}, "html_url": self.url(),
            "base": {"ref": "main", "sha": base, "repo": {"full_name": "o/r"}},
            "head": {"ref": self.branch, "sha": head, "repo": from},
            "created_at": "2026-01-02T03:04:05Z", "updated_at": "2026-01-02T03:04:05Z",
            "additions": 1, "deletions": 0, "changed_files": 1, "labels": [],
        })
    }

    fn threads(&self, head: &str) -> Value {
        let page = json!({"hasNextPage": false, "endCursor": null});
        json!({"data": {"viewer": {"login": "me"}, "repository": {
            "viewerPermission": "WRITE",
            "pullRequest": {
                "id": format!("PR_{}", self.number), "headRefOid": head,
                "headRepository": self.from.map(|path| json!({"nameWithOwner": path})),
                "pending": {"nodes": []},
                "reviewThreads": {"pageInfo": page, "nodes": []},
            },
        }}})
    }

    fn listed(&self, base: &str, head: &str) -> Value {
        json!({
            "number": self.number, "title": self.title(), "headRefName": self.branch,
            "baseRefName": "main", "baseRefOid": base, "headRefOid": head,
            "author": {"login": "ada"}, "url": self.url(), "isDraft": false,
            "isCrossRepository": self.crosses(),
            "headRepository": self.from.map(|path| json!({"nameWithOwner": path})),
        })
    }

    fn fork(&self, head: &str) -> Value {
        let (owner, name) = self.from.and_then(|p| p.split_once('/')).unzip();
        json!({
            "number": self.number, "isCrossRepository": self.crosses(),
            "maintainerCanModify": self.editable, "headRefName": self.branch,
            "headRepositoryOwner": owner.map(|login| json!({"login": login})),
            "headRepository": name.map(|name| json!({"name": name})),
            "headRefOid": head, "baseRefName": "main",
        })
    }
}

fn script(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
}

/// Runs git in `repo` as the user would in a terminal; what it printed.
pub(super) fn git(repo: &Path, args: &[&str]) -> Done<String> {
    let out = Command::new("git").current_dir(repo).args(args).output()?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git {args:?}: {why}").into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
