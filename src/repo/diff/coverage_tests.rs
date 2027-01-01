//! The coverage chip and marks in words: a report of another revision is conspicuous, and a
//! mark's name tells unknown from uncovered.
use super::*;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn gutter(trust: Trust) -> Gutter {
    Gutter {
        report: "lcov.info".into(),
        sha: SHA.into(),
        trust,
        ci: false,
        marks: HashMap::new(),
    }
}

#[test]
fn a_report_of_another_revision_gets_a_conspicuous_stale_chip() {
    let (text, tip, warn) = banner_text(&gutter(Trust::Other("fedcba9876543210".into())));
    assert!(warn);
    assert!(
        text.contains("fedcba98") && text.contains("stale"),
        "{text}"
    );
    assert!(
        tip.contains("01234567") && tip.contains("lcov.info.sha"),
        "{tip}"
    );
    let (text, _, warn) = banner_text(&gutter(Trust::Current));
    assert!(!warn);
    assert!(
        text.contains("lcov.info") && text.contains("01234567"),
        "{text}"
    );
    for trust in [
        Trust::EditedAfter,
        Trust::Undetermined,
        Trust::IndexDiffers,
        Trust::NoRevision,
    ] {
        let (text, _, warn) = banner_text(&gutter(trust.clone()));
        assert!(warn, "{trust:?}");
        assert!(
            text.contains("not applied") || text.contains("stale"),
            "{text}"
        );
    }
}

#[test]
fn a_staged_tree_report_names_the_tree_and_says_when_it_went_stale() {
    let tree = "fedcba9876543210fedcba9876543210fedcba98";
    let (text, tip, warn) = banner_text(&gutter(Trust::StagedTree(tree.into())));
    assert!(!warn);
    assert!(
        text.contains("lcov.info") && text.contains("fedcba98") && text.contains("staged"),
        "{text}"
    );
    assert!(tip.contains("Green"), "{tip}");
    for trust in [Trust::Restaged(tree.into()), Trust::StagedOnly(tree.into())] {
        let (text, tip, warn) = banner_text(&gutter(trust.clone()));
        assert!(warn, "{trust:?}");
        assert!(
            text.contains("fedcba98") && text.contains("not applied"),
            "{text}"
        );
        assert!(
            tip.contains("lcov.info.sha") && tip.contains("fedcba98"),
            "{tip}"
        );
    }
    let (text, _, _) = banner_text(&gutter(Trust::Restaged(tree.into())));
    assert!(text.contains("stale"), "{text}");
    crate::i18n::set_language("de");
    let (german, _, _) = banner_text(&gutter(Trust::Restaged(tree.into())));
    crate::i18n::set_language("en-US");
    assert!(
        german.contains("veraltet") && german.contains("fedcba98"),
        "{german}"
    );
}

#[test]
fn the_stale_chip_is_said_in_every_language() {
    let g = gutter(Trust::Other("fedcba9876543210".into()));
    crate::i18n::set_language("de");
    let (german, _, _) = banner_text(&g);
    let unknown = mark_text(Mark::Unknown);
    crate::i18n::set_language("en-US");
    let (english, _, _) = banner_text(&g);
    assert_ne!(german, english);
    assert!(
        german.contains("veraltet") && german.contains("fedcba98"),
        "{german}"
    );
    assert_ne!(unknown, mark_text(Mark::Unknown));
    // Unknown never reads as uncovered.
    assert_ne!(mark_text(Mark::Unknown), mark_text(Mark::Uncovered));
    assert!(mark_text(Mark::Covered(1)).contains("1 time"));
    assert!(mark_text(Mark::Covered(3)).contains("3 times"));
}

fn line(kind: Kind, new: Option<u32>) -> super::super::DiffLine {
    super::super::DiffLine {
        kind,
        old: None,
        new,
        text: String::new(),
        raw: String::new(),
    }
}

/// Lines 1 (unchanged), 2 (added) and one removed.
fn data() -> DiffData {
    DiffData {
        lines: vec![
            line(Kind::Context, Some(1)),
            line(Kind::Add, Some(2)),
            line(Kind::Del, None),
        ],
        ..Default::default()
    }
}

fn answer(trust: Trust) -> Result<Option<Arc<Gutter>>, String> {
    let mut g = gutter(trust);
    g.marks = HashMap::from([(1, Mark::Covered(1)), (2, Mark::Uncovered)]);
    Ok(Some(Arc::new(g)))
}

#[test]
fn only_the_new_side_of_added_lines_gets_a_mark() {
    let data = data();
    let mut overlay = Overlay::default();
    let ticket = overlay.begin(7, 1, SHA);
    overlay.accept(ticket, answer(Trust::Current));
    assert_eq!(overlay.mark(&data, 0), None);
    assert_eq!(overlay.mark(&data, 1), Some(Mark::Uncovered));
    assert_eq!(overlay.mark(&data, 2), None);
    // Turned off by any route: forgotten, so it is read afresh when turned on.
    overlay.sync(true);
    assert_eq!(overlay.mark(&data, 1), Some(Mark::Uncovered));
    overlay.sync(false);
    assert_eq!(overlay.mark(&data, 1), None);
    assert_eq!(overlay.asked, None);
}

#[test]
fn only_the_latest_read_is_taken() {
    let data = data();
    let mut overlay = Overlay::default();
    let first = overlay.begin(1, 10, SHA);
    // Off and on again before the first read answered: a second read of the same lines.
    let second = overlay.begin(1, 10, SHA);
    overlay.accept(first, answer(Trust::Current));
    assert_eq!(
        overlay.mark(&data, 1),
        None,
        "an older read's answer is dropped"
    );
    overlay.accept(second, answer(Trust::Current));
    assert_eq!(overlay.mark(&data, 1), Some(Mark::Uncovered));
}

#[test]
fn a_gutter_read_again_is_kept_only_pending_and_only_for_the_same_revision() {
    let data = data();
    let mut overlay = Overlay::default();
    let ticket = overlay.begin(1, 10, SHA);
    overlay.accept(ticket, answer(Trust::Current));
    // A refresh, same lines, same revision: kept, but its marks say unknown until the answer,
    // and the banner says it is being checked.
    let refresh = overlay.begin(2, 10, SHA);
    assert!(overlay.pending);
    assert_eq!(overlay.mark(&data, 1), Some(Mark::Unknown));
    overlay.accept(refresh, answer(Trust::EditedAfter));
    assert!(!overlay.pending);
    assert_eq!(overlay.mark(&data, 1), Some(Mark::Uncovered));
    // HEAD moved (or a commit was made): the old verdict isn't kept at all.
    let _moved = overlay.begin(3, 10, "fedcba9876543210fedcba9876543210fedcba98");
    assert_eq!(overlay.mark(&data, 1), None);
    assert!(!overlay.pending);
    // Nor for other lines, nor when the tab doesn't know the revision.
    let again = overlay.begin(4, 10, SHA);
    overlay.accept(again, answer(Trust::Current));
    let _other = overlay.begin(5, 11, SHA);
    assert_eq!(overlay.mark(&data, 1), None);
    let again = overlay.begin(6, 10, SHA);
    overlay.accept(again, answer(Trust::Current));
    let _unknown = overlay.begin(7, 10, "");
    assert_eq!(overlay.mark(&data, 1), None);
}

/// On a mark at the edge of the numbers, only what the mark says shows, not what a click on
/// the numbers does (nor nothing, where they can be clicked).
#[test]
fn hovering_a_mark_says_what_it_means_over_numbers_that_take_notes() -> Result<(), String> {
    use egui_kittest::{Harness, kittest::Queryable};
    for (local, partial) in [(true, true), (true, false), (false, false)] {
        let mut overlay = Overlay::default();
        let ticket = overlay.begin(7, 1, SHA);
        overlay.accept(ticket, answer(Trust::Current));
        let mut view = crate::repo::DiffView::new(DiffKey::Commit {
            hash: SHA.into(),
            path: "a.rs".into(),
        });
        let mut lines = data();
        lines.spans = vec![None; lines.lines.len()];
        lines.changed = vec![None; lines.lines.len()];
        view.data = Some(Ok(lines));
        let review = crate::repo::pr_review::DiffReview {
            marks: Default::default(),
            target: None,
            path: "a.rs".into(),
            local,
        };
        let fonts = std::cell::Cell::new(false);
        let mut h = Harness::builder()
            .with_size([600.0, 300.0])
            .build_ui(move |ui| {
                if !fonts.replace(true) {
                    crate::theme::install_fonts(ui.ctx());
                    return;
                }
                if let Some(Ok(data)) = &view.data {
                    let mut rows = super::super::rows::Rows::new(
                        ui,
                        &view,
                        data,
                        Some(&review),
                        partial,
                        false,
                    );
                    rows.coverage = Some(&overlay);
                    rows.show(ui, "a.rs", &mut Vec::new());
                }
            });
        h.run_steps(3);
        let says = mark_text(Mark::Uncovered);
        h.get_by_label(&says).hover();
        h.run_steps(60);
        let shown = h.get_all_by_label(&says).count();
        assert_eq!(shown, 2, "the mark and its tooltip ({local}, {partial})");
        let others = ["repo-core-2314", "repo-core-2315", "repo-core-2316"];
        for other in others.map(crate::i18n::text) {
            assert!(h.query_by_label(other).is_none(), "{other}");
        }
    }
    Ok(())
}
