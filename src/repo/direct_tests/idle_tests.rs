//! What a tab in the background isn't suspended for.

#[test]
fn a_tab_getting_coverage_is_not_idle() {
    use crate::repo::diff::coverage::Import;
    let ctx = egui::Context::default();
    let mut tab = crate::repo::RepoTab::new_deferred("/inert/import-idle".into(), &ctx);
    let failed = Import::Failed {
        said: "no".into(),
        artifacts: Vec::new(),
    };
    tab.coverage_imports.insert("a".into(), failed);
    assert!(tab.idle());
    tab.coverage_imports.insert("b".into(), Import::Fetching);
    assert!(!tab.idle());
}
