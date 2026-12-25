//! Insights read ownership follows both the forge preference and the repository namespace.
use super::{Kind, RepoTab};
#[cfg(test)]
pub(super) mod namespace_tests;

#[derive(PartialEq, Eq)]
pub(super) struct Namespace {
    path: std::path::PathBuf,
    connection: crate::connections::Context,
    generation: u64,
}

impl Namespace {
    pub(super) fn capture(tab: &RepoTab) -> Self {
        Self {
            path: tab.path.clone(),
            connection: crate::connections::current(),
            generation: crate::connections::generation(),
        }
    }

    pub(super) fn current(&self, tab: &RepoTab) -> bool {
        self.generation != u64::MAX && *self == Self::capture(tab)
    }
}

/// Only this page's current repository lifetime may run a read continuation.
pub(super) struct Read {
    namespace: Namespace,
    lifetime: std::sync::Weak<()>,
}

impl Read {
    pub(super) fn capture(tab: &RepoTab) -> Self {
        Self {
            namespace: Namespace::capture(tab),
            lifetime: tab
                .insights
                .as_ref()
                .map_or_else(std::sync::Weak::new, |view| {
                    std::sync::Arc::downgrade(&view.read_lifetime)
                }),
        }
    }

    pub(super) fn current(&self, tab: &RepoTab) -> bool {
        self.namespace.current(tab)
            && self
                .lifetime
                .upgrade()
                .zip(tab.insights.as_ref())
                .is_some_and(|(old, view)| std::sync::Arc::ptr_eq(&old, &view.read_lifetime))
    }
}

impl RepoTab {
    pub(in crate::repo) fn invalidate_forge_insights(&mut self) {
        if let Some(view) = &mut self.insights {
            view.ci_path = Default::default();
            view.deploy = Default::default();
            view.review_heat = Default::default();
            view.pr = None;
            view.loaded.remove(&Kind::CiPath);
            view.loaded.remove(&Kind::Deploy);
            view.loaded.remove(&Kind::ReviewHeat);
            view.constellation.invalidate_forge();
            if view.impact.invalidate_forge() {
                view.loaded.remove(&Kind::Impact);
            }
            if view.transform.invalidate_forge() {
                view.loaded.remove(&Kind::Transform);
            }
        }
    }

    /// Account/transport, worktree and suspend transitions retire every repository read.
    pub(in crate::repo) fn invalidate_repository_insights(&mut self) {
        self.invalidate_forge_insights();
        if let Some(view) = &mut self.insights {
            view.read_lifetime = std::sync::Arc::new(());
            view.loaded.clear();
            view.constellation = Default::default();
            view.conflict_radar = Default::default();
            view.impact.retire_repository();
            view.transform.retire_repository();
            view.evolution.retire_repository();
            view.churn.retire_repository();
            view.coupling.retire_repository();
            view.coverage.retire_repository();
            view.ribbons.retire_repository();
            view.cherry_plan.retire_repository();
            view.patch_ledger.retire_repository();
        }
    }

    /// The same repository is read again (the window has the focus back, F5): what is shown
    /// stays until then, and a rehearsal goes on.
    pub(in crate::repo) fn reread_repository_context(&mut self) {
        let kept = self.insights.as_mut().map(|view| {
            let plan = std::mem::take(&mut view.cherry_plan);
            (plan, view.patch_ledger.kept())
        });
        self.invalidate_repository_context();
        if let (Some(view), Some((plan, ledger))) = (&mut self.insights, kept) {
            view.cherry_plan = plan;
            view.patch_ledger = ledger;
        }
    }

    /// [`Self::insight_then`] for work whose `then` lets go of something: it runs too, with what
    /// `failed` makes of the error, when the work broke off.
    pub(super) fn insight_or<T: Send + 'static>(
        &self,
        ctx: &egui::Context,
        failed: impl FnOnce(String) -> T + Send + 'static,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut RepoTab, T, &egui::Context) + Send + 'static,
    ) {
        let request = Read::capture(self);
        let work = move || crate::git::offline(work);
        self.then_or(ctx, false, failed, work, move |tab, result, ctx| {
            tab.sync_insights_context(ctx);
            if request.current(tab) {
                then(tab, result, ctx);
            }
        });
    }

    /// Esc, when the page is open: whether it is. A field or an open menu that had the keys as
    /// the page was last drawn let go of them before this is asked, and that is all Esc does.
    pub(in crate::repo) fn insights_back(&self, acts: &mut Vec<crate::repo::Action>) -> bool {
        let Some(view) = &self.insights else {
            return false;
        };
        if !view.holds_keys {
            acts.push(crate::repo::Action::Insights(super::InsightsAct::Back));
        }
        true
    }

    /// Observe shared A→B→A preferences and route changes before reads, replies or painting.
    pub(in crate::repo) fn sync_insights_context(&mut self, ctx: &egui::Context) {
        let (_, epoch) = super::super::forge_selection::lifetime(ctx, self.repo_key());
        let namespace = Namespace::capture(self);
        let Some(view) = &self.insights else { return };
        let changed_namespace = view.namespace.as_ref().is_some_and(|old| *old != namespace);
        let changed_forge = view.forge_epoch.is_some_and(|old| old != epoch);
        if changed_namespace {
            self.invalidate_repository_insights();
        } else if changed_forge {
            self.invalidate_forge_insights();
        }
        if let Some(view) = &mut self.insights {
            view.forge_epoch = Some(epoch);
            view.namespace = Some(namespace);
        }
    }
}
