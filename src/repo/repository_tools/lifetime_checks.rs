//! The production owner and the tab's invalidation adapter, on a real tab.
use super::*;
use crate::connections;
fn tab(ctx: &egui::Context) -> RepoTab {
    let mut tab = RepoTab::new_deferred("repo-a".into(), ctx);
    tab.outbox_reading = true;
    tab.outbox_last = Some(std::time::Instant::now());
    tab.busy_op = Some("mutation".into());
    // The context is observed for the first time here, not as a change.
    tab.repository_tool_scope(ctx);
    tab
}
fn receipts() -> Result<Data, String> {
    Ok(Data::StateReceipts(Vec::new()))
}
#[test]
fn repository_a_b_a_cannot_revive_success_or_error() {
    let ctx = egui::Context::default();
    for error in [false, true] {
        let mut tab = tab(&ctx);
        let epoch = tab.deferred.epoch();
        let ticket = tab.prepare_repository_tool(Tool::Refs, &ctx);
        tab.invalidate_repository_tool_requests();
        tab.path = "repo-b".into();
        tab.invalidate_repository_tool_requests();
        tab.path = "repo-a".into();
        let _new = tab.prepare_repository_tool(Tool::Refs, &ctx);
        tab.complete_repository_tool(
            &ticket,
            if error {
                Err("old error".into())
            } else {
                receipts()
            },
            &ctx,
        );
        assert!(matches!(&*tab.dialog, Some(Dialog::RepositoryTools(o)) if o.result.is_none()));
        assert!(tab.deferred.epoch() > epoch + 1);
    }
}
#[test]
fn alpha_beta_out_of_order_success_and_error_preserve_beta_and_consent() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    tab.prepare_repository_tool(Tool::Virtuals, &ctx);
    let scope = tab.repository_tool_scope(&ctx);
    let Some(Dialog::RepositoryTools(owner)) = tab.dialog_mut() else {
        unreachable!("the tool was just opened")
    };
    let alpha = owner.restart(scope.clone(), owner::Update::Prepared);
    let beta = owner.restart(scope, owner::Update::Prepared);
    tab.complete_repository_tool(&beta, receipts(), &ctx);
    let Some(Dialog::RepositoryTools(owner)) = tab.dialog_mut() else {
        unreachable!("the tool was just opened")
    };
    owner.acknowledged = true;
    for result in [receipts(), Err("alpha failed".into())] {
        tab.complete_repository_tool(&alpha, result, &ctx);
        assert!(matches!(&*tab.dialog, Some(Dialog::RepositoryTools(o))
            if o.acknowledged && matches!(o.result, Some(Ok(Data::StateReceipts(_))))));
    }
}
#[test]
fn close_reopen_and_suspend_resume_discard_old_reads() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    let closed = tab.prepare_repository_tool(Tool::Refs, &ctx);
    tab.close_dialog();
    tab.prepare_repository_tool(Tool::Refs, &ctx);
    tab.complete_repository_tool(&closed, receipts(), &ctx);
    assert!(matches!(&*tab.dialog, Some(Dialog::RepositoryTools(o)) if o.result.is_none()));
    let suspended = tab.prepare_repository_tool(Tool::Refs, &ctx);
    tab.invalidate_repository_tool_requests();
    assert!(tab.dialog.is_none());
    assert!(!tab.outbox_reading && tab.outbox_last.is_none());
    assert_eq!(tab.busy_op.as_deref(), Some("mutation"));
    tab.prepare_repository_tool(Tool::Refs, &ctx);
    tab.complete_repository_tool(&suspended, Err("suspended".into()), &ctx);
    assert!(matches!(&*tab.dialog, Some(Dialog::RepositoryTools(o)) if o.result.is_none()));
}
#[test]
fn locally_observed_connection_and_signin_changes_advance_epoch() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    let old = tab.prepare_repository_tool(Tool::Refs, &ctx);
    let epoch = tab.deferred.epoch();
    let before = tab.connection_context.clone();
    let other = connections::Context {
        git_config: Some("/recording-only/other-route".into()),
        ..Default::default()
    };
    other.run(|| tab.repository_tool_scope(&ctx));
    before.run(|| tab.repository_tool_scope(&ctx));
    let returned = tab.deferred.epoch();
    assert!(returned > epoch + 1, "{epoch} to {returned}");
    before.run(|| {
        tab.prepare_repository_tool(Tool::Refs, &ctx);
        tab.complete_repository_tool(&old, receipts(), &ctx);
        assert!(matches!(&*tab.dialog, Some(Dialog::RepositoryTools(o)) if o.result.is_none()));
        tab.https_generation += 1;
        tab.repository_tool_scope(&ctx);
    });
    assert!(tab.deferred.epoch() > returned);
    assert!(tab.dialog.is_none());
}
#[test]
fn epoch_rejects_returned_context_even_when_detached_owner_id_is_unchanged() {
    let ctx = egui::Context::default();
    let mut tab = tab(&ctx);
    let read = effects::Read {
        tool: Tool::Outbox,
        query: String::new(),
    };
    let (mut owner, ticket) = Owner::open(&read, tab.repository_tool_scope(&ctx));
    let id = owner.id;
    tab.invalidate_repository_tool_requests();
    tab.path = "repo-b".into();
    tab.invalidate_repository_tool_requests();
    tab.path = "repo-a".into();
    let returned = tab.repository_tool_scope(&ctx);
    for result in [receipts(), Err("old failure".into())] {
        owner.complete(&ticket, &returned, result);
        assert_eq!(owner.id, id);
        assert!(owner.result.is_none());
    }
}
/// Intended: what the tools dialog shows, and the consent given in it, are of the repository as
/// it was. A refresh (F5, or the window focused again) retires that, so the dialog closes; any
/// other dialog stays, and so does an operation the tool started.
#[test]
fn a_refresh_closes_the_tools_dialog_and_no_other() {
    let ctx = egui::Context::default();
    for by_key in [false, true] {
        let mut tab = tab(&ctx);
        tab.life.shown(std::time::Instant::now());
        tab.loading = true;
        let refresh = |tab: &mut RepoTab| {
            if by_key {
                tab.refresh(&ctx);
            } else {
                tab.refresh_on_focus(&ctx);
            }
        };
        tab.prepare_repository_tool(Tool::Refs, &ctx);
        refresh(&mut tab);
        assert!(tab.dialog.is_none());
        assert_eq!(tab.busy_op.as_deref(), Some("mutation"));
        tab.show_dialog(Dialog::confirm("Reset", String::new(), "Go", vec![], None));
        refresh(&mut tab);
        assert!(matches!(&*tab.dialog, Some(Dialog::Confirm { title, .. }) if title == "Reset"));
    }
}
