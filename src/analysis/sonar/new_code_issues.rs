//! The findings of the new code: paged `api/issues/search`, the worst first when a server has
//! more than are listed.

use std::collections::HashSet;

use super::super::Failure;
use super::super::findings::Finding;
use super::Edition;
use super::client::{Auth, Client, encoded, project};
use super::new_code::Scope;
use super::parse::{self, Version};

/// Issues per page. The API allows 500; smaller pages keep answers far below the body bound.
pub(super) const PAGE_SIZE: usize = 100;
/// Findings listed at most; more are counted but not listed.
pub(super) const LISTED: usize = 1_000;

/// `components` replaced `componentKeys` in Server 10.2 (still accepted there as deprecated).
const COMPONENTS_SINCE: Version = Version {
    major: 10,
    minor: 2,
};
/// `inNewCodePeriod` replaced `sinceLeakPeriod` in Server 9.4.
const IN_NEW_CODE_SINCE: Version = Version { major: 9, minor: 4 };
/// `impactSeverities` came with the impacts, which decide the severity shown, in Server 10.2.
const IMPACTS_SINCE: Version = COMPONENTS_SINCE;
/// It takes `BLOCKER` and `INFO` since Server 10.8.
const FIVE_IMPACTS_SINCE: Version = Version {
    major: 10,
    minor: 8,
};

/// One filter per severity, worst first.
const IMPACT_SEVERITIES: &[&str] = &[
    "&impactSeverities=BLOCKER",
    "&impactSeverities=HIGH",
    "&impactSeverities=MEDIUM",
    "&impactSeverities=LOW",
    "&impactSeverities=INFO",
];
/// The same from Server 10.2 to 10.7.
const THREE_IMPACT_SEVERITIES: &[&str] = &[
    "&impactSeverities=HIGH",
    "&impactSeverities=MEDIUM",
    "&impactSeverities=LOW",
];
/// The same on older servers.
const LEGACY_SEVERITIES: &[&str] = &[
    "&severities=BLOCKER",
    "&severities=CRITICAL",
    "&severities=MAJOR",
    "&severities=MINOR",
    "&severities=INFO",
];

/// The findings read so far.
#[derive(Default)]
pub(super) struct Found {
    /// Each once, at most [`LISTED`].
    pub findings: Vec<Finding>,
    /// How many the server has.
    pub total: usize,
    /// Whether any issue belonged to another branch or pull request.
    pub foreign: bool,
    seen: HashSet<String>,
}

impl Found {
    fn add(&mut self, issue: parse::Issue, scope: Scope<'_>, link: &str) {
        if !scope.owns(&issue) {
            self.foreign = true;
        } else if self.findings.len() < LISTED && self.seen.insert(issue.key.clone()) {
            self.findings.push(Finding {
                link: format!("{link}{}", encoded(&issue.key)),
                key: issue.key,
                rule: issue.rule,
                message: issue.message,
                path: issue.path,
                line: issue.line,
                severity: issue.class.severity,
                qualities: issue.class.qualities,
                status: issue.status,
            });
        }
    }
}

impl<F: FnMut(&str, Auth) -> Result<String, Failure>> Client<F> {
    fn older(&self, since: Version) -> bool {
        self.version.is_some_and(|v| v < since)
    }

    /// The unchanging part of every page's query.
    fn issue_query(&self, key: &str, scope: Scope<'_>) -> String {
        let cloud = self.account.edition == Edition::Cloud;
        let component = if cloud || self.older(COMPONENTS_SINCE) {
            "componentKeys"
        } else {
            "components"
        };
        let new_code = match scope {
            // A pull request's analysis is all new code.
            Scope::PullRequest(_) => "",
            _ if cloud || self.older(IN_NEW_CODE_SINCE) => "&sinceLeakPeriod=true",
            _ => "&inNewCodePeriod=true",
        };
        format!(
            "{component}={key}{}{new_code}&resolved=false&s=FILE_LINE&asc=true&ps={PAGE_SIZE}",
            scope.params()
        )
    }

    fn severity_filters(&self) -> &'static [&'static str] {
        if self.older(IMPACTS_SINCE) {
            LEGACY_SEVERITIES
        } else if self.older(FIVE_IMPACTS_SINCE) {
            THREE_IMPACT_SEVERITIES
        } else {
            IMPACT_SEVERITIES
        }
    }

    fn issue_page(
        &mut self,
        query: &str,
        page: usize,
        project_key: &str,
    ) -> Result<parse::IssuePage, Failure> {
        let body = project(self.get(&format!("api/issues/search?{query}&p={page}")))?;
        parse::issues(&body, project_key)
    }

    /// Reads the findings, at most [`LISTED`]. A server with more is asked severity by severity:
    /// those left out are then the least severe, not whatever is in the last files.
    pub(super) fn issues(
        &mut self,
        key: &str,
        project_key: &str,
        scope: Scope<'_>,
    ) -> Result<Found, Failure> {
        let query = self.issue_query(key, scope);
        let link = format!(
            "{}/project/issues?id={key}{}&open=",
            self.account.base(),
            scope.params()
        );
        let first = self.issue_page(&query, 1, project_key)?;
        let total = first.total;
        let mut found = Found::default();
        let mut add = |answer: parse::IssuePage| {
            for issue in answer.issues {
                found.add(issue, scope, &link);
            }
            found.findings.len() < LISTED
        };
        let mut by_file = Some(first);
        if total > LISTED {
            for filter in self.severity_filters() {
                let query = format!("{query}{filter}");
                let first = match self.issue_page(&query, 1, project_key) {
                    // An older server that doesn't tell its version: then in the order of files.
                    Err(Failure::Http(400)) if self.version.is_none() => break,
                    first => first?,
                };
                by_file = None;
                if !self.pages(&query, first, project_key, &mut add)? {
                    break;
                }
            }
        }
        if let Some(first) = by_file {
            self.pages(&query, first, project_key, &mut add)?;
        }
        found.total = total.max(found.findings.len());
        Ok(found)
    }

    /// Hands `first` and the pages after it to `add`, until the server's total is reached or
    /// `add` wants no more (the result).
    fn pages(
        &mut self,
        query: &str,
        first: parse::IssuePage,
        project_key: &str,
        add: &mut impl FnMut(parse::IssuePage) -> bool,
    ) -> Result<bool, Failure> {
        let mut answer = first;
        let mut page = 1;
        loop {
            let last = answer.issues.len() < PAGE_SIZE
                || page * PAGE_SIZE >= answer.total
                || page == LISTED / PAGE_SIZE;
            if !add(answer) {
                return Ok(false);
            }
            if last {
                return Ok(true);
            }
            page += 1;
            answer = self.issue_page(query, page, project_key)?;
        }
    }
}
