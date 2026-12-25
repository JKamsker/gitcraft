//! New-code metrics and findings of one analysis (issue #203, slice 2): `api/measures/component`
//! and paged `api/issues/search` for the branch or pull request, then a second read of the
//! analysis identity, so that results read while another analysis landed are never presented
//! as the observed analysis's.

use std::collections::HashSet;

use super::super::findings::{Finding, Metric, Report};
use super::super::gate::Analysis;
use super::super::{Failure, Query, Target};
use super::Edition;
use super::client::{Auth, Client, encoded, project};
use super::parse::{self, Version};

/// Issues per page. The API allows 500; smaller pages keep answers far below the body bound.
pub(super) const PAGE_SIZE: usize = 100;
/// Pages read at most (1,000 findings); more are counted but not listed.
pub(super) const MAX_PAGES: usize = 10;

/// `components` replaced `componentKeys` in Server 10.2 (still accepted there as deprecated).
const COMPONENTS_SINCE: Version = Version {
    major: 10,
    minor: 2,
};
/// `inNewCodePeriod` replaced `sinceLeakPeriod` in Server 9.4.
const IN_NEW_CODE_SINCE: Version = Version { major: 9, minor: 4 };

/// Metric sets, newest first. A server that does not know a key answers 400 ("The following
/// metric keys are not found"), and the next, older set is asked: software-quality counts
/// (Server 10.8+, Cloud), security hotspots (8.2+), and what every supported version has.
const METRIC_SETS: [&str; 3] = [
    "new_software_quality_reliability_issues,new_software_quality_security_issues,\
     new_software_quality_maintainability_issues,new_bugs,new_vulnerabilities,new_code_smells,\
     new_security_hotspots,new_coverage,new_duplicated_lines_density,new_lines,coverage,\
     duplicated_lines_density",
    "new_bugs,new_vulnerabilities,new_code_smells,new_security_hotspots,new_coverage,\
     new_duplicated_lines_density,new_lines,coverage,duplicated_lines_density",
    "new_bugs,new_vulnerabilities,new_code_smells,new_coverage,new_duplicated_lines_density,\
     new_lines,coverage,duplicated_lines_density",
];

/// A server metric key as a shown metric; `true` for the software-quality counts, which are
/// preferred over the legacy ones when a server reports both.
fn metric(key: &str) -> Option<(Metric, bool)> {
    Some(match key {
        "new_software_quality_reliability_issues" => (Metric::NewReliability, true),
        "new_bugs" => (Metric::NewReliability, false),
        "new_software_quality_security_issues" => (Metric::NewSecurity, true),
        "new_vulnerabilities" => (Metric::NewSecurity, false),
        "new_software_quality_maintainability_issues" => (Metric::NewMaintainability, true),
        "new_code_smells" => (Metric::NewMaintainability, false),
        "new_security_hotspots" => (Metric::NewHotspots, false),
        "new_coverage" => (Metric::NewCoverage, false),
        "new_duplicated_lines_density" => (Metric::NewDuplications, false),
        "new_lines" => (Metric::NewLines, false),
        "coverage" => (Metric::Coverage, false),
        "duplicated_lines_density" => (Metric::Duplications, false),
        _ => return None,
    })
}

fn normalize(raw: Vec<(String, f64)>) -> Vec<(Metric, f64)> {
    let mut found: Vec<(Metric, f64, bool)> = Vec::new();
    for (key, value) in raw {
        let Some((metric, preferred)) = metric(&key) else {
            continue;
        };
        match found.iter_mut().find(|(m, ..)| *m == metric) {
            Some(slot) if preferred && !slot.2 => *slot = (metric, value, true),
            Some(_) => {}
            None => found.push((metric, value, preferred)),
        }
    }
    found.sort_by_key(|(m, ..)| *m);
    found.into_iter().map(|(m, v, _)| (m, v)).collect()
}

/// Which analysis of the project the requests select.
#[derive(Clone, Copy, Debug)]
enum Scope<'a> {
    /// Asked without a branch parameter, as slice 1 asks the main branch.
    Main(&'a str),
    Branch(&'a str),
    PullRequest(&'a str),
}

impl Scope<'_> {
    fn params(self) -> String {
        match self {
            Scope::Main(_) => String::new(),
            Scope::Branch(name) => format!("&branch={}", encoded(name)),
            Scope::PullRequest(key) => format!("&pullRequest={}", encoded(key)),
        }
    }

    /// Whether an issue the server labelled so belongs here. Issues of the main branch carry
    /// no label; a label of another branch or pull request is never accepted.
    fn owns(self, issue: &parse::Issue) -> bool {
        let pull_request = issue.pull_request.as_deref();
        match self {
            Scope::Main(name) | Scope::Branch(name) => {
                pull_request.is_none() && issue.branch.as_deref().is_none_or(|b| b == name)
            }
            Scope::PullRequest(key) => pull_request.is_none_or(|p| p == key),
        }
    }
}

impl<F: FnMut(&str, Auth) -> Result<String, Failure>> Client<F> {
    pub(super) fn read_new_code(
        &mut self,
        query: &Query,
        analysis: &Analysis,
    ) -> Result<Option<Report>, Failure> {
        if !super::project_key(&query.project) {
            return Err(Failure::ProjectNotFound);
        }
        self.prepare()?;
        let key = encoded(&query.project);
        self.same_organization(&key)?;
        let scope = match &query.target {
            Target::Branch(name) => match self.branches(&key)?.iter().find(|b| &b.name == name) {
                // Another branch's results never stand in for an unknown one.
                None => return Ok(None),
                Some(branch) if branch.is_main => Scope::Main(name),
                Some(_) => Scope::Branch(name),
            },
            Target::PullRequest(pr) => {
                if self.pull_request_row(&key, pr)?.is_none() {
                    return Ok(None);
                }
                Scope::PullRequest(pr)
            }
        };
        let measures = self.measures(&key, scope)?;
        let (findings, total, foreign) = self.issues(&key, &query.project, scope)?;
        let unchanged = self.same_analysis(&key, scope, analysis)?;
        let mut report = Report {
            measures,
            findings,
            total,
            consistent: unchanged && !foreign,
            ..Report::default()
        };
        report.sort();
        Ok(Some(report))
    }

    fn measures(&mut self, key: &str, scope: Scope<'_>) -> Result<Vec<(Metric, f64)>, Failure> {
        for keys in METRIC_SETS {
            let path = format!(
                "api/measures/component?component={key}{}&metricKeys={keys}",
                scope.params()
            );
            match project(self.get(&path)) {
                Ok(body) => return Ok(normalize(parse::measures(&body)?)),
                Err(Failure::Http(400)) => {}
                Err(e) => return Err(e),
            }
        }
        // No set is known: the metrics are missing, not the findings.
        Ok(Vec::new())
    }

    /// The unchanging part of every page's query.
    fn issue_query(&self, key: &str, scope: Scope<'_>) -> String {
        let cloud = self.account.edition == Edition::Cloud;
        let older = |since| self.version.is_some_and(|v| v < since);
        let component = if cloud || older(COMPONENTS_SINCE) {
            "componentKeys"
        } else {
            "components"
        };
        let new_code = match scope {
            // A pull request's analysis is all new code.
            Scope::PullRequest(_) => "",
            _ if cloud || older(IN_NEW_CODE_SINCE) => "&sinceLeakPeriod=true",
            _ => "&inNewCodePeriod=true",
        };
        format!(
            "{component}={key}{}{new_code}&resolved=false&s=FILE_LINE&asc=true&ps={PAGE_SIZE}",
            scope.params()
        )
    }

    /// Reads pages until the server's total is reached, at most [`MAX_PAGES`]. Returns the
    /// findings (each once), the total and whether any issue belonged elsewhere.
    fn issues(
        &mut self,
        key: &str,
        project_key: &str,
        scope: Scope<'_>,
    ) -> Result<(Vec<Finding>, usize, bool), Failure> {
        let query = self.issue_query(key, scope);
        let link = format!(
            "{}/project/issues?id={key}{}&open=",
            self.account.base(),
            scope.params()
        );
        let mut seen = HashSet::new();
        let mut findings = Vec::new();
        let mut total = 0;
        let mut foreign = false;
        for page in 1..=MAX_PAGES {
            let body = project(self.get(&format!("api/issues/search?{query}&p={page}")))?;
            let answer = parse::issues(&body, project_key)?;
            total = answer.total;
            let count = answer.issues.len();
            for issue in answer.issues {
                if !scope.owns(&issue) {
                    foreign = true;
                } else if seen.insert(issue.key.clone()) {
                    findings.push(Finding {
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
            if count < PAGE_SIZE || page.saturating_mul(PAGE_SIZE) >= total {
                break;
            }
        }
        Ok((findings, total.max(seen.len()), foreign))
    }

    /// Whether the newest analysis is still the observed one after the reads.
    fn same_analysis(
        &mut self,
        key: &str,
        scope: Scope<'_>,
        observed: &Analysis,
    ) -> Result<bool, Failure> {
        if let Scope::PullRequest(pr) = scope {
            return Ok(self.pull_request_row(key, pr)?.is_some_and(|row| {
                row.sha.is_some() && row.sha == observed.revision && row.date == observed.date
            }));
        }
        let path = format!(
            "api/project_analyses/search?project={key}{}&ps=1",
            scope.params()
        );
        let newest = parse::latest_analysis(&project(self.get(&path))?)?;
        Ok(newest.is_some_and(|a| {
            a.key.is_some() && a.key == observed.key && a.revision == observed.revision
        }))
    }
}
