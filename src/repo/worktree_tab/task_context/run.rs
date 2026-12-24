//! Running a task context's commands: in a terminal tab of their own, in the worktree they
//! reproduce the problem in. The terminals belong to another feature, so this only asks for
//! one; it doesn't touch their state.

use crate::repo::RepoTab;

/// The command line for the commands typed (one per line): the next one runs only when the
/// one before it worked. One that ends in `\` goes on in the line below. None when there is
/// nothing to run.
pub(super) fn script(commands: &str) -> Option<String> {
    let commands = commands.replace("\r\n", "\n").replace("\\\n", " ");
    // Each line's own status decides: `set -e` would go on after a failure left of `&&`.
    let lines: Vec<String> = (commands.lines().map(str::trim))
        .filter(|c| !c.is_empty())
        .map(|c| format!("eval {} || exit $?", crate::remote::sh_quote(c)))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

impl RepoTab {
    /// Runs the commands typed in the window. Only for the branch checked out here: anywhere
    /// else they would run on other files than the context is about.
    pub(super) fn run_task_commands(&mut self, ctx: &egui::Context) {
        let Some(window) = &self.task_context.window else {
            return;
        };
        if window.unavailable || self.refs.current.as_deref() != Some(window.branch.as_str()) {
            return;
        }
        if let Some(script) = script(&window.draft.commands) {
            let name = window.branch.clone();
            self.run_in_terminal(&name, &script, ctx);
        }
    }
}
