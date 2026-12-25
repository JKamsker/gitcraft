//! Provider-independent new-code results (issue #203, slice 2): measures and findings of one
//! analysis, normalized across SonarQube's two issue taxonomies.
//!
//! - **Legacy** (every version, deprecated since Server 10.2): one `severity` (`BLOCKER`,
//!   `CRITICAL`, `MAJOR`, `MINOR`, `INFO`) and one `type` (`BUG`, `VULNERABILITY`,
//!   `CODE_SMELL`, and `SECURITY_HOTSPOT` before 8.2).
//! - **Impacts** (Server 10.2+ and Cloud): a list of software qualities (`RELIABILITY`,
//!   `SECURITY`, `MAINTAINABILITY`), each with a severity (`LOW`, `MEDIUM`, `HIGH`, and `INFO`
//!   and `BLOCKER` since 10.8).
//!
//! Both are mapped onto the impact scale the way SonarQube maps them itself between its
//! Standard Experience and Multi-Quality Rule modes. Impacts win when a server sends both.

use serde::{Deserialize, Serialize};

use super::gate::Verdict;

/// Severity on the impact scale, least severe first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Severity {
    Info,
    Low,
    Medium,
    High,
    Blocker,
}

impl Severity {
    /// Most severe first, for pickers.
    pub(crate) const ALL: [Self; 5] = [
        Self::Blocker,
        Self::High,
        Self::Medium,
        Self::Low,
        Self::Info,
    ];

    /// The localized name; `None` (a severity gitcraft doesn't recognize) reads *Unknown*.
    pub(crate) fn label(severity: Option<Self>) -> &'static str {
        crate::i18n::text(match severity {
            Some(Self::Blocker) => "analysis-severity-blocker",
            Some(Self::High) => "analysis-severity-high",
            Some(Self::Medium) => "analysis-severity-medium",
            Some(Self::Low) => "analysis-severity-low",
            Some(Self::Info) => "analysis-severity-info",
            None => "analysis-severity-unknown",
        })
    }

    fn legacy(raw: &str) -> Option<Self> {
        Some(match raw {
            "BLOCKER" => Self::Blocker,
            "CRITICAL" => Self::High,
            "MAJOR" => Self::Medium,
            "MINOR" => Self::Low,
            "INFO" => Self::Info,
            _ => return None,
        })
    }

    fn impact(raw: &str) -> Option<Self> {
        Some(match raw {
            "BLOCKER" => Self::Blocker,
            "HIGH" => Self::High,
            "MEDIUM" => Self::Medium,
            "LOW" => Self::Low,
            "INFO" => Self::Info,
            _ => return None,
        })
    }
}

/// The software quality a finding affects (the legacy issue type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Quality {
    /// Legacy `BUG`.
    Reliability,
    /// Legacy `VULNERABILITY` (and `SECURITY_HOTSPOT` before 8.2).
    Security,
    /// Legacy `CODE_SMELL`.
    Maintainability,
}

impl Quality {
    pub(crate) const ALL: [Self; 3] = [Self::Reliability, Self::Security, Self::Maintainability];

    /// The localized name.
    pub(crate) fn label(self) -> &'static str {
        crate::i18n::text(match self {
            Self::Reliability => "analysis-quality-reliability",
            Self::Security => "analysis-quality-security",
            Self::Maintainability => "analysis-quality-maintainability",
        })
    }

    fn legacy(raw: &str) -> Option<Self> {
        Some(match raw {
            "BUG" => Self::Reliability,
            "VULNERABILITY" | "SECURITY_HOTSPOT" => Self::Security,
            "CODE_SMELL" => Self::Maintainability,
            _ => return None,
        })
    }

    fn impact(raw: &str) -> Option<Self> {
        Some(match raw {
            "RELIABILITY" => Self::Reliability,
            "SECURITY" => Self::Security,
            "MAINTAINABILITY" => Self::Maintainability,
            _ => return None,
        })
    }
}

/// How a finding was classified, as the server described it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::analysis) struct Class {
    /// The highest severity; `None` when the server sent none gitcraft recognizes.
    pub severity: Option<Severity>,
    /// Affected qualities, most severe first, without repeats.
    pub qualities: [Option<Quality>; 3],
}

impl Class {
    /// Classifies by the issue's `impacts` (pairs of software quality and severity) when any
    /// is recognized, else by its legacy `severity` and `type`.
    pub(in crate::analysis) fn of(
        impacts: &[(&str, &str)],
        severity: Option<&str>,
        kind: Option<&str>,
    ) -> Self {
        let mut pairs: Vec<(Severity, Quality)> = impacts
            .iter()
            .filter_map(|(q, s)| Some((Severity::impact(s)?, Quality::impact(q)?)))
            .collect();
        if pairs.is_empty() {
            let severity = severity.and_then(Severity::legacy);
            let quality = kind.and_then(Quality::legacy);
            return Self {
                severity,
                qualities: [quality, None, None],
            };
        }
        pairs.sort_by(|a, b| b.cmp(a));
        let mut qualities = [None; 3];
        let mut next = 0;
        for (_, quality) in &pairs {
            if next < qualities.len() && !qualities.contains(&Some(*quality)) {
                qualities[next] = Some(*quality);
                next += 1;
            }
        }
        Self {
            severity: pairs.first().map(|p| p.0),
            qualities,
        }
    }

    #[cfg(test)]
    pub(in crate::analysis) fn qualities(&self) -> impl Iterator<Item = Quality> + '_ {
        self.qualities.iter().flatten().copied()
    }
}

/// One unresolved finding in the new code of an analysis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Finding {
    /// The server's issue key.
    pub key: String,
    /// The rule, e.g. `rust:S1481`.
    pub rule: String,
    pub message: String,
    /// The file relative to the project root; `None` for project-level findings.
    pub path: Option<String>,
    /// The first line of the finding (1-based), when it has one.
    pub line: Option<u32>,
    /// The highest severity; `None` when the server sent none gitcraft recognizes.
    pub severity: Option<Severity>,
    /// Affected qualities, most severe first, without repeats.
    pub qualities: [Option<Quality>; 3],
    /// The issue's workflow status (`OPEN`, `CONFIRMED`, …), when sent.
    pub status: Option<String>,
    /// The finding on the server.
    pub link: String,
}

impl Finding {
    pub(crate) fn qualities(&self) -> impl Iterator<Item = Quality> + '_ {
        self.qualities.iter().flatten().copied()
    }
}

/// The metrics shown; each provider maps its own metric keys onto these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Metric {
    NewReliability,
    NewSecurity,
    NewMaintainability,
    NewHotspots,
    NewCoverage,
    NewDuplications,
    NewLines,
    /// Project-wide (overall code) coverage of the same branch or pull request.
    Coverage,
    /// Project-wide (overall code) duplicated-lines density.
    Duplications,
}

impl Metric {
    /// In display order: new code first, then the overall values for context.
    pub(crate) const ALL: [Self; 9] = [
        Self::NewReliability,
        Self::NewSecurity,
        Self::NewMaintainability,
        Self::NewHotspots,
        Self::NewCoverage,
        Self::NewDuplications,
        Self::NewLines,
        Self::Coverage,
        Self::Duplications,
    ];

    /// Whether the value is a percentage rather than a count.
    pub(crate) fn percent(self) -> bool {
        matches!(
            self,
            Self::NewCoverage | Self::NewDuplications | Self::Coverage | Self::Duplications
        )
    }
}

/// The new-code metrics and findings of one analysis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Report {
    /// Only the metrics the server reported; a missing one is unknown, not zero.
    pub measures: Vec<(Metric, f64)>,
    /// Sorted by severity (most severe first), then file and line.
    pub findings: Vec<Finding>,
    /// How many the server counted; more than `findings.len()` when the read was capped.
    pub total: usize,
    /// The reads agree: the newest analysis did not change while they ran, and every finding
    /// the server returned belongs to the asked branch or pull request.
    pub consistent: bool,
    /// When gitcraft read it, Unix seconds (the reader of the provider says so).
    pub read: i64,
}

impl Report {
    pub(crate) fn measure(&self, metric: Metric) -> Option<f64> {
        self.measures
            .iter()
            .find(|(m, _)| *m == metric)
            .map(|(_, v)| *v)
    }

    /// Most severe first (unknown severities last), then by file and line.
    pub(in crate::analysis) fn sort(&mut self) {
        self.findings.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.path.cmp(&b.path))
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.key.cmp(&b.key))
        });
    }
}

/// Whether a report may be shown as the findings of the open commit. Only a verdict that
/// proves the analysis is of the open commit qualifies (the rule that allows "Passed"), and
/// only when the reads were consistent with that analysis.
pub(crate) fn verified(verdict: &Verdict, report: &Report) -> bool {
    matches!(verdict, Verdict::Passed | Verdict::Failed) && report.consistent
}

/// The list's filters: a minimum severity and one software quality.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Filter {
    pub severity: Option<Severity>,
    pub quality: Option<Quality>,
}

impl Filter {
    pub(crate) fn matches(&self, finding: &Finding) -> bool {
        self.severity
            .is_none_or(|min| finding.severity.is_some_and(|s| s >= min))
            && self
                .quality
                .is_none_or(|q| finding.qualities().any(|f| f == q))
    }
}

#[cfg(test)]
#[path = "findings_tests.rs"]
mod tests;
