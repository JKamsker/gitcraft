//! A fake Sonar server for the new-code request sequence: fixed routes, paged issues.
use std::cell::RefCell;
use std::rc::Rc;

use super::super::gate::Analysis;
use super::super::{Failure, Query, Target};
use super::client::{Auth, Client};
use super::new_code_issues::PAGE_SIZE;
use super::{Account, Edition};

pub(super) const HEAD: &str = "be6c75b85da526349c44e3978374c95e0b80a96d";
pub(super) const OLD: &str = "bfe36592eb7f9f2708b5d358b5b5f33ed535c8cf";

pub(super) type Calls = Rc<RefCell<Vec<String>>>;
pub(super) type Answer = Result<String, Failure>;

/// The routes of one fake server; `issues(page)` answers `api/issues/search`.
pub(super) struct Server {
    pub version: &'static str,
    pub measures: Vec<Answer>,
    pub issues: Box<dyn Fn(usize) -> Answer>,
    /// `(severity, page)`: what it answers when asked for one severity; else as without.
    pub of_severity: Option<fn(&str, usize) -> Answer>,
    /// The newest analysis of a branch; empty: the project is deleted once metrics are asked for.
    pub newest_key: &'static str,
    pub pr_sha: &'static str,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            version: "10.6.0.92116",
            measures: vec![Ok(
                r#"{"component":{"key":"my:project","measures":[]}}"#.into()
            )],
            issues: Box::new(|_| page(0, 1)),
            of_severity: None,
            newest_key: "AX-1",
            pr_sha: HEAD,
        }
    }
}

pub(super) fn client(
    edition: Edition,
    server: Server,
) -> (Client<impl FnMut(&str, Auth) -> Answer>, Calls) {
    let calls: Calls = Rc::default();
    let seen = calls.clone();
    let account = Account {
        edition,
        origin: match edition {
            Edition::Server => "https://sonar.example.com".into(),
            Edition::Cloud => "https://sonarcloud.io".into(),
        },
        organization: if edition == Edition::Cloud {
            "my-org".into()
        } else {
            String::new()
        },
        secret_ref: "profile-1".into(),
    };
    let mut measures = server.measures.into_iter();
    let mut gone = false;
    let send = move |path: &str, _: Auth| -> Answer {
        seen.borrow_mut().push(path.to_owned());
        let route = path.split('?').next().unwrap_or_default();
        gone |= server.newest_key.is_empty() && route == "api/measures/component";
        match route {
            "api/project_branches/list"
            | "api/project_pull_requests/list"
            | "api/project_analyses/search"
                if gone =>
            {
                Err(Failure::Http(404))
            }
            "api/server/version" => Ok(server.version.into()),
            "api/components/show" => Ok(r#"{"component":{"organization":"my-org"}}"#.into()),
            "api/project_branches/list" => Ok(
                r#"{"branches":[{"name":"main","isMain":true},{"name":"feature/x","isMain":false}]}"#
                    .into(),
            ),
            "api/project_pull_requests/list" => Ok(format!(
                r#"{{"pullRequests":[{{"key":"42","analysisDate":"2024-01-02T03:04:05+0000","commit":{{"sha":"{}"}}}}]}}"#,
                server.pr_sha
            )),
            "api/project_analyses/search" => Ok(format!(
                r#"{{"analyses":[{{"key":"{}","date":"2024-01-02T03:04:05+0000","revision":"{HEAD}"}}]}}"#,
                server.newest_key
            )),
            "api/measures/component" => measures.next().unwrap_or(Err(Failure::Http(404))),
            "api/issues/search" => {
                let p = path
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("p="))
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(0);
                let severity = path
                    .split('&')
                    .find_map(|kv| kv.split_once("everities="))
                    .map(|(_, severity)| severity);
                match (server.of_severity, severity) {
                    (Some(answer), Some(severity)) => answer(severity, p),
                    _ => (server.issues)(p),
                }
            }
            _ => Err(Failure::Http(404)),
        }
    };
    (Client::new(account, send), calls)
}

pub(super) fn issue(n: usize) -> String {
    format!(
        r#"{{"key":"I{n:04}","rule":"rust:S1","component":"my:project:src/f{}.rs","line":{},"message":"m{n}","severity":"MAJOR","type":"CODE_SMELL","status":"OPEN"}}"#,
        n % 7,
        n + 1
    )
}

/// Page `p` of `total` issues, `PAGE_SIZE` per page.
pub(super) fn page(total: usize, p: usize) -> Answer {
    let start = (p.max(1) - 1) * PAGE_SIZE;
    let rows: Vec<String> = (start..total.min(start + PAGE_SIZE)).map(issue).collect();
    Ok(format!(
        r#"{{"paging":{{"pageIndex":{p},"pageSize":{PAGE_SIZE},"total":{total}}},"issues":[{}],"components":[]}}"#,
        rows.join(",")
    ))
}

pub(super) fn query(target: Target) -> Query {
    Query {
        project: "my:project".into(),
        target,
    }
}

pub(super) fn branch(name: &str) -> Query {
    query(Target::Branch(name.into()))
}

pub(super) fn observed() -> Analysis {
    Analysis {
        key: Some("AX-1".into()),
        date: Some("2024-01-02T03:04:05+0000".into()),
        revision: Some(HEAD.into()),
    }
}

pub(super) fn issue_calls(calls: &Calls) -> Vec<String> {
    calls
        .borrow()
        .iter()
        .filter(|p| p.starts_with("api/issues/search"))
        .cloned()
        .collect()
}
