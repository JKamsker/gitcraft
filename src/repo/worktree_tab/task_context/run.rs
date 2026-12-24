//! Running a task context's commands: in a terminal tab of their own, in the worktree they
//! reproduce the problem in. The terminals belong to another feature, so this only asks for
//! one; it doesn't touch their state.

use crate::repo::RepoTab;

/// The command line for the commands typed: the next one runs only when the one before it
/// worked. None when there is nothing to run.
pub(super) fn script(typed: &str) -> Option<String> {
    // Each command's own status decides: `set -e` would go on after a failure left of `&&`.
    let lines: Vec<String> = (commands(typed).iter())
        .map(|c| format!("eval {} || exit $?", crate::remote::sh_quote(c)))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The commands typed, one per line, where a line that ends in `\` goes on in the next one as
/// in `sh`. Saved like this, so a context opened again runs the same.
pub(super) fn commands(typed: &str) -> Vec<String> {
    let mut commands: Vec<String> = Vec::new();
    let mut open = false;
    for line in typed.lines().map(str::trim_end) {
        let mut command = open.then(|| commands.pop()).flatten().unwrap_or_default();
        command.push_str(line);
        open = goes_on(&command);
        if open {
            command.pop();
        }
        commands.push(command);
    }
    (commands.iter().map(|c| c.trim()))
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `command` ends in a `\` that `sh` continues a line at: not itself escaped, nor
/// within `'…'` or a comment. There the next line would become part of it and never run.
fn goes_on(command: &str) -> bool {
    let mut chars = command.chars();
    let mut quote = None;
    let mut in_word = false;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') => quote = None,
            (Some('\''), _) => {}
            (_, '\\') if chars.next().is_none() => return true,
            (_, '\\') => in_word = true,
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '#') if !in_word => return false,
            (None, '\'' | '"') => (quote, in_word) = (Some(c), true),
            (None, _) => in_word = !(c.is_whitespace() || ";&|()".contains(c)),
        }
    }
    false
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
