//! File selection is local; Git/temporary transfers and all data work stay off the UI thread.
pub(super) mod palette;

use super::messages::spawn_or;
use super::{Dialog, Msg, Refresh, RepoTab};
use crate::git;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

static REQUESTS: AtomicU64 = AtomicU64::new(1);
fn loading(tab: &mut RepoTab) -> u64 {
    let id = REQUESTS.fetch_add(1, Ordering::Relaxed);
    tab.dialog = Some(Dialog::BundleLoading(id));
    id
}
fn waiting(tab: &RepoTab, id: u64) -> bool {
    matches!(tab.dialog, Some(Dialog::BundleLoading(n)) if n == id)
}

impl RepoTab {
    pub(super) fn open_bundle_export(&mut self, ctx: &egui::Context) {
        let id = loading(self);
        let repo = self.path.clone();
        self.then_or(
            ctx,
            false,
            Err,
            move || git::bundle_refs(&repo),
            move |tab, result, _| tab.bundle_export_loaded(id, result),
        );
    }
    pub(super) fn open_bundle_inspect(&mut self, ctx: &egui::Context) {
        let Some(file) = rfd::FileDialog::new()
            .set_title(crate::i18n::text("repo-core-0260"))
            .add_filter(crate::i18n::text("repo-core-0261"), &["bundle"])
            .pick_file()
        else {
            return;
        };
        let label = file.display().to_string();
        let repo = self.path.clone();
        let id = loading(self);
        self.then_or(
            ctx,
            false,
            Err,
            move || git::read_bundle_file(&file).and_then(|b| git::inspect_bundle(&repo, b)),
            move |tab, result, _| tab.bundle_inspect_loaded(id, label, result),
        );
    }
    fn bundle_export_loaded(&mut self, id: u64, result: Result<Vec<git::BundleRef>, String>) {
        if !waiting(self, id) {
            return;
        }
        match result {
            Ok(refs) => {
                let selected = refs
                    .iter()
                    .filter(|r| r.name == "HEAD")
                    .map(|r| r.name.clone())
                    .collect::<BTreeSet<_>>();
                self.dialog = Some(Dialog::BundleExport {
                    refs,
                    selected,
                    base: String::new(),
                });
            }
            Err(e) => {
                self.dialog = None;
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-0263", &[("e", e.to_string().into())]),
                    true,
                )));
            }
        }
    }
    fn bundle_inspect_loaded(
        &mut self,
        id: u64,
        label: String,
        result: Result<git::BundlePreview, String>,
    ) {
        if !waiting(self, id) {
            return;
        }
        match result {
            Ok(preview) => {
                self.dialog = Some(Dialog::bundle_incoming(
                    self.path.clone(),
                    self._jobs.0.child(),
                    label,
                    preview,
                ));
            }
            Err(e) => {
                self.dialog = None;
                self.status = Some(crate::repo::Notice::plain((
                    crate::i18n::message("repo-core-0264", &[("e", e.to_string().into())]),
                    true,
                )));
            }
        }
    }
    pub(super) fn export_bundle(
        &mut self,
        refs: Vec<git::BundleRef>,
        base: String,
        ctx: &egui::Context,
    ) {
        if self.busy_op.is_some() {
            return;
        }
        let Some(file) = rfd::FileDialog::new()
            .set_title(crate::i18n::text("repo-core-0265"))
            .set_file_name("repository.bundle")
            .add_filter(crate::i18n::text("repo-core-0261"), &["bundle"])
            .save_file()
        else {
            return;
        };
        let repo = self.path.clone();
        let label = format!("Export bundle to {}", file.display());
        self.bundle_job(label, Refresh::Status, ctx, move || {
            let bytes = git::export_bundle(&repo, &refs, Some(&base))?;
            git::save_bundle_file(&file, &bytes)
        });
    }
    fn bundle_job(
        &mut self,
        label: String,
        refresh: Refresh,
        ctx: &egui::Context,
        job: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) {
        // A previous operation's credential retry must not replay after a bundle failure.
        self.begin_op_anew(label.clone());
        self.status = Some(crate::repo::Notice::plain((format!("{label}…"), false)));
        let failed_label = label.clone();
        spawn_or(
            &self.tx,
            ctx,
            move |e| Msg::BundleDone(failed_label, Err(e), refresh),
            move || Msg::BundleDone(label, job(), refresh),
        );
    }

    pub(super) fn bundle_done(
        &mut self,
        label: String,
        result: Result<(), String>,
        refresh: Refresh,
        ctx: &egui::Context,
    ) {
        self.let_go_busy();
        let ok = result.is_ok();
        let recorded = result
            .as_ref()
            .map(|()| String::new())
            .map_err(Clone::clone);
        // Before the clock goes: the log says how long it took.
        self.log_activity(&label, &recorded, false, false, Vec::new());
        self.end_op();
        // Untrusted prerequisite descriptions are never interpreted as an authentication
        // request or used to retry a previous operation.
        self.status = Some(crate::repo::Notice::plain(match result {
            Ok(()) => (format!("{label}: done"), false),
            Err(e) => (
                crate::i18n::message(
                    "repo-core-0270",
                    &[
                        (
                            "label",
                            crate::repo::messages::display_operation(&label).into(),
                        ),
                        ("e", e.to_string().into()),
                    ],
                ),
                true,
            ),
        }));
        match refresh {
            Refresh::All => self.reload(ctx),
            Refresh::Status => self.reload_status(ctx),
        }
        self.after_op(ok, false, ctx);
        self.link_status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    #[test]
    fn rejected_bundle_read_releases_loading_dialog() {
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred("unread-bundle-repository".into(), &ctx);
        tab.tx.cancel.cancel();
        tab.open_bundle_export(&ctx);
        let start = Instant::now();
        while tab.dialog.is_some() && start.elapsed() < std::time::Duration::from_secs(5) {
            tab.poll(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(tab.dialog.is_none());
        assert!(
            tab.status
                .as_deref()
                .is_some_and(|(s, bad)| *bad && s.contains("cancelled"))
        );
    }

    #[test]
    fn cancelled_and_replaced_bundle_readings_are_not_current() {
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred(std::path::PathBuf::from("."), &ctx);
        let first = loading(&mut tab);
        assert!(waiting(&tab, first));
        tab.dialog = None;
        assert!(!waiting(&tab, first));
        let second = loading(&mut tab);
        assert!(waiting(&tab, second));
        assert!(!waiting(&tab, first));
        for replaced in [false, true] {
            tab.dialog = if replaced {
                Some(Dialog::BundleLoading(second))
            } else {
                None
            };
            tab.bundle_export_loaded(first, Ok(Vec::new()));
            tab.bundle_inspect_loaded(
                first,
                "stale.bundle".into(),
                Ok(git::BundlePreview {
                    refs: Vec::new(),
                    prerequisites: Vec::new(),
                    verification_error: None,
                    bytes: std::sync::Arc::new(Vec::new()),
                    digest: String::new(),
                    repository: String::new(),
                }),
            );
            tab.bundle_export_loaded(first, Err("obsolete export".into()));
            tab.bundle_inspect_loaded(first, "stale.bundle".into(), Err("obsolete inspect".into()));
            assert_eq!(waiting(&tab, second), replaced);
            assert!(tab.status.is_none());
            if !replaced {
                assert!(tab.dialog.is_none());
            }
        }
    }
    #[test]
    fn bundle_completion_records_outcomes_and_resumes_or_drops_queued_operations() {
        use crate::repo::activity::Outcome;
        use crate::repo::running::Waiter;
        let ctx = egui::Context::default();
        let mut tab = RepoTab::new_deferred("/nonexistent/bundle-queue".into(), &ctx);
        tab.gerrit = Some(crate::gerrit::Server {
            remote: "origin".into(),
            web: "https://gerrit.example.invalid".into(),
            project: "app".into(),
            web_warning: None,
        });
        tab.refs.head = "a".repeat(40);
        tab.waiting.push_back(Waiter::Push);
        tab.busy_op = Some("Export bundle".into());
        let long = std::time::Duration::from_millis(1500);
        tab.op_started = Instant::now().checked_sub(long);
        let timed = tab.op_started.is_some();
        tab.bundle_done("Export bundle".into(), Ok(()), Refresh::Status, &ctx);
        assert!(tab.op_started.is_none() && tab.busy_op.is_none());
        assert!(!timed || tab.activity.last().is_some_and(|e| e.took >= long));
        assert!(tab.waiting.is_empty());
        assert!(matches!(tab.dialog, Some(Dialog::GerritReview { .. })));
        assert!(
            tab.activity
                .last()
                .is_some_and(|e| e.label == "Export bundle" && e.outcome == Outcome::Done)
        );
        tab.dialog = None;
        tab.waiting.push_back(Waiter::Push);
        tab.bundle_done(
            "Export bundle".into(),
            Err("missing object".into()),
            Refresh::Status,
            &ctx,
        );
        assert!(tab.waiting.is_empty());
        assert!(tab.dialog.is_none());
        assert!(tab.activity.last().is_some_and(
            |e| matches!(&e.outcome, Outcome::Failed(message) if message == "missing object")
        ));
        assert!(
            tab.status
                .as_deref()
                .is_some_and(|(message, failed)| *failed && message.contains("Push"))
        );
    }
}
