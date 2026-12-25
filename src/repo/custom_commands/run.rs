//! Running a custom command: in the background with its output in a toast, or in a terminal
//! tab of its own. Either way on the repository's machine.

use crate::custom_commands::{self as cc, CustomCommand, OutputTo, Scope};
use crate::repo::RepoTab;
use crate::terminal::{ShellSpec, Terminal};

impl RepoTab {
    /// Runs `command` about `scope`, `answers` being its prompts' answers in their order.
    pub(super) fn run_custom(
        &mut self,
        command: &CustomCommand,
        scope: &Scope,
        answers: &[String],
        ctx: &egui::Context,
    ) {
        if let Some(problem) = command.problem() {
            self.status = Some(crate::repo::Notice::plain((
                format!("{}: {problem}", command.name.trim()),
                true,
            )));
            return;
        }
        let named: Vec<(String, String)> = command
            .prompts
            .iter()
            .zip(answers.iter().chain(std::iter::repeat(&String::new())))
            .map(|(p, a)| (p.variable.clone(), a.clone()))
            .collect();
        if let Some((name, _)) = named.iter().find(|(_, a)| a.contains('\0')) {
            self.status = Some(crate::repo::Notice::plain((
                format!("${name} can't hold a NUL character"),
                true,
            )));
            return;
        }
        let repo = crate::remote::git_path(&self.path);
        let vars = cc::variables(scope, &repo, &named);
        let name = command.name.trim().to_owned();
        match command.output {
            OutputTo::Toast => self.run_custom_captured(name, &vars, &command.command, ctx),
            OutputTo::Terminal => {
                self.open_terminal_running(&name, &vars, &command.command, ctx);
            }
        }
    }

    /// Runs the command in the background; a toast says how it ended, with its last lines.
    fn run_custom_captured(
        &mut self,
        name: String,
        vars: &[(String, String)],
        command: &str,
        ctx: &egui::Context,
    ) {
        let script = cc::captured_program(vars, command);
        let repo = self.path.clone();
        self.toast(crate::repo::Notice::custom_started(name.clone()));
        self.then(
            ctx,
            move || crate::git::run_shell(&repo, &script),
            move |tab, ran, _| {
                let notice = match ran {
                    Ok(out) => crate::repo::Notice::custom_completed(
                        &name,
                        out.code,
                        &out.stdout,
                        &out.stderr,
                    ),
                    Err(e) => crate::repo::Notice::custom_start_failed(name, e),
                };
                tab.toast(notice);
            },
        );
    }

    /// Runs the command line `command` in a terminal tab of its own, `name`, in the
    /// repository's folder on its machine: what another feature asks for to run something
    /// where its output can be read. The tab stays until Enter is pressed.
    pub(in crate::repo) fn run_in_terminal(
        &mut self,
        name: &str,
        command: &str,
        ctx: &egui::Context,
    ) {
        self.open_terminal_running(name, &[], command, ctx);
    }

    fn open_terminal_running(
        &mut self,
        name: &str,
        vars: &[(String, String)],
        command: &str,
        ctx: &egui::Context,
    ) {
        let script = &cc::terminal_program(vars, command, name);
        let (spec, cwd) = match crate::remote::parse(&self.path) {
            Some(target) => {
                let (program, args, _) = crate::remote::terminal_running(&target, script);
                (shell_spec(name, program, args), std::env::temp_dir())
            }
            None => {
                let (program, args) = crate::git::shell_command_here(&self.path, script);
                (shell_spec(name, program, args), self.path.clone())
            }
        };
        self.terminals
            .opened(Terminal::spawn(&cwd, &spec, ctx).map_err(|e| {
                crate::i18n::message(
                    "repo-workflows-custom_commands-run-custom-in-terminal-f33b19b3",
                    &[("name", name.into()), ("e", e.into())],
                )
            }));
    }
}

fn shell_spec(name: &str, program: String, args: Vec<String>) -> ShellSpec {
    ShellSpec {
        label: name.to_owned(),
        program,
        args,
    }
}
