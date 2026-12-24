//! The working-tree file's metadata edits in the menu of the diff header's title.
use super::header_tests::{PATH, harness};
use super::*;
use crate::repo::Dialog;
use egui_kittest::kittest::Queryable;

/// What the title's menu offers for a working-tree file, and what clicking `pick` asks for.
fn title_menu(code: char, area: Area, pick: Option<&str>) -> (Vec<&'static str>, Vec<Action>) {
    let labels = [
        crate::i18n::text("file-metadata-executable-menu"),
        crate::i18n::text("file-metadata-case-menu"),
    ];
    let mut h = harness(1280.0, 1.0, false);
    h.state_mut().0.diff = Some(DiffView::new(DiffKey::Work(StatusFile {
        path: PATH.into(),
        old_path: None,
        code,
        area,
    })));
    h.run_steps(4);
    h.state_mut().1.clear();
    h.get_by_label(PATH).click_secondary();
    h.run_steps(3);
    // The menu is open, whatever it offers.
    h.get_by_label(crate::i18n::text("repo-core-3749"));
    let offered = labels
        .into_iter()
        .filter(|label| h.query_by_label(label).is_some())
        .collect();
    if let Some(label) = pick {
        // The menu is taller than the harness: the entry may be scrolled out of view.
        h.get_by_label(label).click_accesskit();
        h.run_steps(2);
    }
    (offered, std::mem::take(&mut h.state_mut().1))
}

#[test]
fn the_title_menu_offers_the_metadata_edits_of_a_working_tree_file() {
    let bit = crate::i18n::text("file-metadata-executable-menu");
    let case = crate::i18n::text("file-metadata-case-menu");
    for (area, pick, both) in [
        (Area::Staged, bit, true),
        (Area::Staged, case, true),
        (Area::Unstaged, case, false),
    ] {
        let (offered, acts) = title_menu('M', area, Some(pick));
        assert_eq!(offered, if both { vec![bit, case] } else { vec![case] });
        let opened = acts
            .iter()
            .any(|a| matches!(a, Action::Dialog(Dialog::FileMetadata(_))));
        assert!(opened, "{pick} opens its dialog");
    }
    for (code, area) in [('D', Area::Staged), ('?', Area::Untracked)] {
        assert!(title_menu(code, area, None).0.is_empty(), "{code}");
    }
}
