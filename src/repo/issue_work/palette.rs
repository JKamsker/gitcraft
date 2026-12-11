//! Command-palette contributions owned by this feature, composed by `RepoTab::additional_palette_items`.
use crate::repo::Action;
use crate::repo::actions::PaletteContribution;
use crate::repo::issue_work::IssueAct;

pub(in crate::repo) fn items() -> [PaletteContribution; 1] {
    [(
        "Start work from an issue…".into(),
        "issue".into(),
        Action::Issue(IssueAct::OpenPicker),
    )]
}
