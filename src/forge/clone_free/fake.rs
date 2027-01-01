//! A `gh` that answers from files, for the tests of a review without a clone. It stands in for
//! the real one on the test's thread only, and there is no repository anywhere near it.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::Source;
use crate::connections::TEST_PROGRAMS;
use crate::forge::{Forge, Hosting};

pub(crate) const BASE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub(crate) const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub(crate) const MERGE_BASE: &str = "cccccccccccccccccccccccccccccccccccccccc";

/// An endpoint asked for is a file named after it; `gh pr view` and GraphQL have one each. What
/// is sent is written down, and taken unless there is a file that says otherwise: a mutation's
/// is named as it is, another's after its endpoint, behind `sent_`.
const SCRIPT: &str = r#"#!/bin/sh
here=${0%/*}
printf '%s\n' "$*" >> "$here/log"
sends=
for arg; do case "$arg" in repos/*|rate_limit) endpoint=$arg;; --input) sends=1;; esac; done
key=
if test "$sends"; then
  input=$(cat)
  case "$input" in
  *'"mutation('*) key=$(printf '%s' "$input" | sed 's/.*{ \([A-Za-z]*\)(input.*/\1/');;
  *'"query"'*) ;;
  *) key=sent_$(printf '%s' "$endpoint" | tr -c 'A-Za-z0-9' '_');;
  esac
fi
if test "$key"; then
  printf '%s %s\n' "$key" "$input" >> "$here/sent"
  if test -f "$here/$key.error"; then cat "$here/$key.error" >&2; exit 1; fi
  if test -f "$here/$key"; then cat "$here/$key"; else printf '{}'; fi
  exit 0
fi
case "$1 $2" in
'auth token') printf fixture-token; exit 0;;
'pr view') key=pr_view;;
'api graphql') key=graphql;;
*) key=$(printf '%s' "$endpoint" | tr -c 'A-Za-z0-9' '_');;
esac
if test -f "$here/$key.error"; then cat "$here/$key.error" >&2; exit 1; fi
if test -f "$here/$key.cut"; then
  cat "$here/$key.cut"; echo 'transform: short source buffer' >&2; exit 1
fi
if test -f "$here/$key"; then cat "$here/$key"; exit 0; fi
printf 'HTTP/2.0 404 Not Found\r\n\r\n{"message":"Not Found"}'
exit 1
"#;

pub(crate) struct FakeGh {
    dir: tempfile::TempDir,
    before: Option<PathBuf>,
}

impl FakeGh {
    pub(crate) fn new() -> std::io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("gh");
        std::fs::write(&path, SCRIPT)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        let before = TEST_PROGRAMS.with(|map| map.borrow_mut().insert("gh".into(), path));
        Ok(Self { dir, before })
    }

    /// One that knows pull request 7 of `o/r` in full: two files, a comment, a review, a thread
    /// and two checks.
    pub(crate) fn with_pull_request() -> std::io::Result<Self> {
        let gh = Self::new()?;
        gh.answers("repos/o/r/pulls/7", &overview())?;
        gh.answers(FILES, &json!([changed(HEAD), added(HEAD)]))?;
        gh.says("pr_view", &view().to_string())?;
        gh.says("graphql", &threads().to_string())?;
        gh.answers(
            &format!("repos/o/r/compare/{BASE}...{HEAD}?per_page=1&page=2"),
            &json!({"merge_base_commit": {"sha": MERGE_BASE}}),
        )?;
        gh.file(HEAD, "src/lib.rs", "fn one() {}\nfn two() {}\n")?;
        gh.file(MERGE_BASE, "src/lib.rs", "fn one() {}\n")?;
        Ok(gh)
    }

    /// Answers `endpoint` with status 200 and `body`.
    pub(crate) fn answers(&self, endpoint: &str, body: &Value) -> std::io::Result<()> {
        self.replies(endpoint, "200 OK", &[], &body.to_string())
    }

    pub(crate) fn replies(
        &self,
        endpoint: &str,
        status: &str,
        headers: &[&str],
        body: &str,
    ) -> std::io::Result<()> {
        let mut text = format!("HTTP/2.0 {status}\r\n");
        for header in headers {
            text += header;
            text += "\r\n";
        }
        self.says(endpoint, &format!("{text}\r\n{body}"))
    }

    /// Prints `text` for `endpoint` as it is.
    pub(crate) fn says(&self, endpoint: &str, text: &str) -> std::io::Result<()> {
        let _ = std::fs::remove_file(self.dir.path().join(key(endpoint) + ".error"));
        std::fs::write(self.dir.path().join(key(endpoint)), text)
    }

    /// Fails for `endpoint` with `text` as the error.
    pub(crate) fn fails(&self, endpoint: &str, text: &str) -> std::io::Result<()> {
        std::fs::write(self.dir.path().join(key(endpoint) + ".error"), text)
    }

    /// Starts to answer `endpoint` with `body`, and fails before its end.
    pub(crate) fn breaks_off(&self, endpoint: &str, body: &str) -> std::io::Result<()> {
        let text = format!("HTTP/2.0 200 OK\r\n\r\n{body}");
        std::fs::write(self.dir.path().join(key(endpoint) + ".cut"), text)
    }

    pub(crate) fn file(&self, commit: &str, path: &str, text: &str) -> std::io::Result<()> {
        let endpoint = format!("repos/o/r/contents/{path}?ref={commit}");
        self.replies(&endpoint, "200 OK", &[], text)
    }

    /// Every command run so far, one a line.
    pub(crate) fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("log")).unwrap_or_default()
    }

    /// What was sent so far, oldest first: where to (see [`SCRIPT`]), and what.
    pub(crate) fn sent(&self) -> Vec<(String, Value)> {
        let sent = std::fs::read_to_string(self.dir.path().join("sent")).unwrap_or_default();
        sent.lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(to, what)| {
                let what: Value = serde_json::from_str(what).unwrap_or_default();
                let input = what.pointer("/variables/input").cloned();
                (to.to_owned(), input.unwrap_or(what))
            })
            .collect()
    }

    /// How many commands so far had `part` in them.
    pub(crate) fn asked(&self, part: &str) -> usize {
        self.log()
            .lines()
            .filter(|line| line.contains(part))
            .count()
    }
}

impl Drop for FakeGh {
    fn drop(&mut self) {
        TEST_PROGRAMS.with(|map| match self.before.take() {
            Some(path) => map.borrow_mut().insert("gh".into(), path),
            None => map.borrow_mut().remove("gh"),
        });
    }
}

fn key(endpoint: &str) -> String {
    endpoint
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub(crate) const FILES: &str = "repos/o/r/pulls/7/files?per_page=50&page=1";

pub(crate) fn hosting() -> Hosting {
    Hosting {
        forge: Forge::GitHub,
        host: "github.com".into(),
        path: "o/r".into(),
        web: "https://github.com".into(),
    }
}

pub(crate) fn source() -> Option<Source> {
    Source::new(hosting(), 7)
}

pub(crate) fn overview() -> Value {
    json!({
        "number": 7, "title": "Add two", "body": "It adds **two**.", "state": "open",
        "merged": false, "draft": false, "user": {"login": "ada"},
        "html_url": "https://github.com/o/r/pull/7",
        "base": {"ref": "main", "sha": BASE, "repo": {"full_name": "o/r"}},
        "head": {"ref": "two", "sha": HEAD, "repo": {"full_name": "ada/r"}},
        "created_at": "2026-01-02T03:04:05Z", "updated_at": "2026-01-02T03:04:05Z",
        "additions": 2, "deletions": 0, "changed_files": 2, "labels": [{"name": "feature"}],
    })
}

fn listed(path: &str, head: &str) -> String {
    format!("https://api.github.com/repos/o/r/contents/{path}?ref={head}")
}

pub(crate) fn changed(head: &str) -> Value {
    json!({
        "filename": "src/lib.rs", "status": "modified", "additions": 1, "deletions": 0,
        "contents_url": listed("src%2Flib.rs", head),
        "patch": "@@ -1 +1,2 @@\n fn one() {}\n+fn two() {}",
    })
}

pub(crate) fn added(head: &str) -> Value {
    json!({
        "filename": "logo.png", "status": "added", "additions": 0, "deletions": 0,
        "contents_url": listed("logo.png", head),
    })
}

/// One the pull request deletes: GitHub lists it at the merge base, where it still is.
pub(crate) fn deleted() -> Value {
    json!({
        "filename": "src/gone.rs", "status": "removed", "additions": 0, "deletions": 1,
        "contents_url": listed("src%2Fgone.rs", MERGE_BASE),
        "patch": "@@ -1 +0,0 @@\n-fn gone() {}",
    })
}

pub(crate) fn view() -> Value {
    json!({
        "number": 7, "title": "Add two", "body": "It adds **two**.", "state": "OPEN",
        "isDraft": false, "author": {"login": "ada"}, "url": "https://github.com/o/r/pull/7",
        "baseRefName": "main", "baseRefOid": BASE, "headRefName": "two", "headRefOid": HEAD,
        "createdAt": "2026-01-02T03:04:05Z", "updatedAt": "2026-01-02T03:04:05Z",
        "additions": 2, "deletions": 0, "changedFiles": 2,
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "reviewDecision": "APPROVED",
        "labels": [{"name": "feature"}],
        "statusCheckRollup": [
            {"__typename": "CheckRun", "name": "build", "status": "COMPLETED",
             "conclusion": "SUCCESS", "detailsUrl": "https://ci.example/build"},
            {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED",
             "conclusion": "FAILURE", "detailsUrl": "https://ci.example/lint"},
        ],
        "commits": [{"oid": HEAD, "messageHeadline": "Add two", "authors": [{"login": "ada"}]}],
        "comments": [{"author": {"login": "bob"}, "createdAt": "2026-01-02T04:00:00Z",
                      "body": "Nice idea", "url": "https://github.com/o/r/pull/7#c1"}],
        "reviews": [{"author": {"login": "eve"}, "submittedAt": "2026-01-02T05:00:00Z",
                     "state": "APPROVED", "body": "Ship it"}],
    })
}

pub(crate) fn threads() -> Value {
    json!({"data": {"repository": {
        "viewerPermission": "READ",
        "pullRequest": {
            "id": "PR_1", "headRefOid": HEAD, "viewerDidAuthor": false,
            "reviewThreads": {
                "pageInfo": {"hasNextPage": false, "endCursor": null},
                "nodes": [{
                    "id": "T1", "isResolved": false, "isOutdated": false, "path": "src/lib.rs",
                    "line": 2, "originalLine": 2, "diffSide": "RIGHT",
                    "comments": {"nodes": [{
                        "id": "C1", "author": {"login": "eve"}, "body": "Why two?",
                        "createdAt": "2026-01-02T05:00:00Z",
                        "url": "https://github.com/o/r/pull/7#d1",
                    }]},
                }],
            },
        },
    }}})
}
