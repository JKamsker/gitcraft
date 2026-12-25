//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::diff::annotations::AnnotationsAct;
use crate::repo::diff::{DiffAct, coverage::CoverageAct, findings::FindingsAct};

/// Downloading DVC-tracked data, whose pointer files the diff renders.
pub(in crate::repo) fn dvc() -> [PaletteContribution; 1] {
    [(
        "DVC: Pull".into(),
        "data download remote".into(),
        Action::DvcPull,
    )]
}

/// Showing or hiding test coverage in the diff gutter.
pub(in crate::repo) fn coverage() -> [PaletteContribution; 1] {
    [(
        crate::i18n::text("diff-coverage-toggle").to_owned(),
        "coverage lcov cobertura gutter tests".to_owned(),
        Action::Diff(DiffAct::Coverage(CoverageAct::Toggle)),
    )]
}

/// Showing or hiding SonarQube findings in the diff gutter.
pub(in crate::repo) fn findings() -> [PaletteContribution; 1] {
    [(
        crate::i18n::text("diff-findings-toggle").to_owned(),
        "sonarqube sonarcloud findings issues gutter quality".to_owned(),
        Action::Diff(DiffAct::Findings(FindingsAct::Toggle)),
    )]
}

/// Showing or hiding the repository's own analyzers in diffs.
pub(in crate::repo) fn annotations() -> [PaletteContribution; 1] {
    [(
        crate::i18n::text("diff-annotations-toggle").to_owned(),
        "analyzer lint annotations summaries gutter gitcraft analyzers.json".to_owned(),
        Action::Diff(DiffAct::Annotations(AnnotationsAct::Toggle)),
    )]
}
