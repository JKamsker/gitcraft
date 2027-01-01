//! The central lifecycle must call invalidation at each transition, including A→B→A.
use super::*;
impl RepoTab {
    /// Advance the feature epoch and discard transient reads, cache and consent.
    /// Keep operation handles/accounting: executing mutations still require op_done.
    pub(in crate::repo) fn invalidate_repository_tool_requests(&mut self) {
        self.deferred.reset_requests();
        self.outbox_reading = false;
        self.outbox_last = None;
        if let Some(Dialog::RepositoryTools(owner)) = self.dialog_mut() {
            owner.invalidate();
            self.close_dialog();
        }
    }
    /// Observe locally available changes before starting or completing any tool job.
    /// This supplements, but cannot replace, invalidation at central transitions.
    pub(super) fn repository_tool_scope(&mut self, ctx: &egui::Context) -> owner::Scope {
        self.observe_repository_tool_scope(ctx);
        owner::Scope::current(self, ctx)
    }
    /// [`Self::repository_tool_scope`] for those that look after the tab and seldom start a
    /// job: as long as nothing changed it copies nothing.
    pub(super) fn observe_repository_tool_scope(&mut self, ctx: &egui::Context) {
        self.notice_connections(ctx);
        match self.deferred.context() {
            Some(seen) if seen.is_current(self, ctx) => return,
            Some(_) => self.invalidate_repository_tool_requests(),
            None => {}
        }
        let current = owner::Scope::current(self, ctx);
        self.deferred.remember_context(current);
    }
    pub(super) fn complete_repository_tool(
        &mut self,
        ticket: &owner::Request,
        result: Result<Data, String>,
        ctx: &egui::Context,
    ) {
        let current = self.repository_tool_scope(ctx);
        if let Some(Dialog::RepositoryTools(state)) = self.dialog_mut() {
            let effect = state.complete(ticket, &current, result);
            actions::settlement(self, effect);
        }
    }
    pub(super) fn prepare_repository_tool(
        &mut self,
        tool: Tool,
        ctx: &egui::Context,
    ) -> owner::Request {
        let scope = self.repository_tool_scope(ctx);
        let read = effects::Read {
            tool,
            query: String::new(),
        };
        let (state, ticket) = Owner::open(&read, scope);
        self.show_dialog(Dialog::RepositoryTools(Box::new(state)));
        ticket
    }
}

impl owner::Scope {
    pub(super) fn current(tab: &RepoTab, ctx: &egui::Context) -> Self {
        let profile = crate::settings::Settings::get(ctx).profile();
        Self {
            path: tab.path.clone(),
            profile: crate::git::profile_config(),
            epoch: tab.deferred.epoch(),
            connection: tab.connection_context.clone(),
            selected_connection: crate::connections::current(),
            profile_id: profile.id,
            choices: profile.connections,
            signin: tab.https_generation,
        }
    }
    /// Whether [`Self::current`] would be equal, without making it.
    fn is_current(&self, tab: &RepoTab, ctx: &egui::Context) -> bool {
        let Self {
            path,
            profile,
            epoch,
            connection,
            selected_connection,
            profile_id,
            choices,
            signin,
        } = self;
        *path == tab.path
            && *epoch == tab.deferred.epoch()
            && *signin == tab.https_generation
            && *connection == tab.connection_context
            // The git config is the selected connection's own.
            && *profile == selected_connection.git_config
            && crate::connections::is_current(selected_connection)
            && crate::settings::Settings::with(ctx, |settings| {
                let same = |now: &crate::settings::UserProfile| {
                    *profile_id == now.id && *choices == now.connections
                };
                match settings.profile_in_use() {
                    Some(now) => same(now),
                    None => same(&Default::default()),
                }
            })
    }
}
