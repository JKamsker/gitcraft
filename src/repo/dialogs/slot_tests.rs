use super::*;

fn tab() -> RepoTab {
    let ctx = egui::Context::default();
    RepoTab::new_deferred("/nowhere/dialog-slot".into(), &ctx)
}

#[test]
fn one_dialog_is_open_at_a_time() {
    let mut tab = tab();
    assert!(tab.dialog.is_none() && tab.dialog_mut().is_none());
    tab.show_dialog(Dialog::ContentRecovery);
    tab.show_dialog(Dialog::PushError("refused".into()));
    assert!(matches!(&*tab.dialog, Some(Dialog::PushError(e)) if e == "refused"));
    tab.close_dialog();
    assert!(tab.dialog.is_none());
}

/// What a feature gave up on goes; a dialog opened since is somebody else's.
#[test]
fn a_feature_closes_only_the_dialog_it_knows() {
    let mut tab = tab();
    let mine = |open: &Dialog| matches!(open, Dialog::WorkingDraftLoading);
    assert!(!tab.close_dialog_if(mine));
    tab.show_dialog(Dialog::ContentRecovery);
    assert!(!tab.close_dialog_if(mine));
    assert!(matches!(*tab.dialog, Some(Dialog::ContentRecovery)));
    tab.show_dialog(Dialog::WorkingDraftLoading);
    assert!(tab.close_dialog_if(mine));
    assert!(tab.dialog.is_none());
}

#[test]
fn a_feature_changes_what_its_dialog_holds() {
    let mut tab = tab();
    tab.show_dialog(Dialog::PushError("first".into()));
    if let Some(Dialog::PushError(error)) = tab.dialog_mut() {
        *error = "second".into();
    }
    assert!(matches!(tab.take_dialog(), Some(Dialog::PushError(e)) if e == "second"));
    assert!(tab.dialog.is_none());
}

/// An answer that comes late opens nothing over the dialog open by then, the agent ones
/// included, and says so.
#[test]
fn a_late_answer_opens_its_dialog_only_over_none() {
    let mut tab = tab();
    assert!(tab.may_open_late("Merge side") && tab.status.is_none());
    tab.show_dialog(Dialog::ContentRecovery);
    assert!(!tab.may_open_late("Merge side"));
    assert!(matches!(*tab.dialog, Some(Dialog::ContentRecovery)));
    let status = tab.take_status().map(|s| s.raw().clone());
    assert!(
        status
            .as_ref()
            .is_some_and(|(said, failed)| *failed && said.starts_with("Merge side: not started")),
        "{status:?}"
    );
    tab.close_dialog();
    let ctx = egui::Context::default();
    tab.agent_act(crate::repo::agents::AgentAct::OpenStart, &ctx);
    assert!(!tab.may_open_late("Merge side"));
}

/// The windows of features that take over the tab count too, but for those whose own sign-in
/// asks past them.
#[test]
fn the_windows_of_features_count_as_a_dialog() {
    let ctx = egui::Context::default();
    let mut tab = tab();
    assert!(!tab.dialog_open());
    tab.open_fence(&ctx);
    assert!(tab.dialog_open() && tab.dialog_open_besides_network_windows());
    tab.fence.editor = None;
    tab.bake_act(crate::repo::bakeoff::BakeAct::OpenPicker, &ctx);
    assert!(tab.dialog_open() && tab.dialog_open_besides_network_windows());
    tab.bake_act(crate::repo::bakeoff::BakeAct::ClosePicker, &ctx);
    assert!(!tab.dialog_open());
    tab.keep_both = Some(crate::repo::conflict::KeepBoth::Reading("file".into()));
    assert!(tab.dialog_open() && tab.dialog_open_besides_network_windows());
    tab.keep_both = None;
    tab.apply_storage_act(crate::repo::lfs_storage::StorageAct::OpenPanel, &ctx);
    assert!(tab.dialog_open() && !tab.dialog_open_besides_network_windows());
}
