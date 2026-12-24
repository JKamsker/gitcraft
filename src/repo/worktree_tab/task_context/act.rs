//! What a branch's task context is asked: opening it (from the branch menu, the worktree
//! switcher or the palette), saving, removing, reading it again,
//! running its commands and closing it. The root
//! [`Action`](crate::repo::Action) routes these here in one arm.

use crate::repo::RepoTab;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TaskAct {
    /// Open the context of this local branch (short name); of the one checked out for none.
    Open(Option<String>),
    Save,
    Delete,
    /// Read it again and check it against the repository, keeping what is typed.
    Refresh,
    /// Run the commands typed, in a terminal tab.
    Run,
    Close,
}

impl RepoTab {
    pub(in crate::repo) fn task_context_act(&mut self, act: TaskAct, ctx: &egui::Context) {
        match act {
            TaskAct::Open(branch) => self.open_task_context(branch, ctx),
            TaskAct::Save => self.save_task_context(ctx),
            TaskAct::Delete => self.delete_task_context(ctx),
            TaskAct::Refresh => self.read_task_context(false, ctx),
            TaskAct::Run => self.run_task_commands(ctx),
            TaskAct::Close => self.task_context.window = None,
        }
    }
}
