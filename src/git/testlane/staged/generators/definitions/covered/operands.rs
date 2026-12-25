//! The options of runners after which another word belongs to the option, before what is run.

/// Runners, the letters of such options (`-e`, or last of several: `-euo pipefail`) and their
/// long names. Those that name what is run (`-m tools.gen`) are left out: it isn't data.
const OPERANDS: [(&[&str], &str, &[&str]); 14] = [
    (
        &["ash", "bash", "dash", "fish", "ksh", "sh", "zsh"],
        "oO",
        &["init-file", "rcfile"],
    ),
    (&["py", "python"], "WX", &["check-hash-based-pycs"]),
    (
        &["bun", "node", "nodejs", "ts-node", "tsx"],
        "rCP",
        &[
            "conditions",
            "experimental-loader",
            "import",
            "loader",
            "project",
            "require",
        ],
    ),
    (&["ruby"], "rICE", &[]),
    (&["perl"], "I", &[]),
    (&["php"], "cdz", &["define", "php-ini"]),
    (&["lua"], "l", &[]),
    (
        &["java"],
        "p",
        &["classpath", "class-path", "cp", "module-path"],
    ),
    (&["powershell", "pwsh"], "", &["ep", "executionpolicy"]),
    (&["nice"], "n", &["adjustment"]),
    (&["env"], "uC", &["chdir", "unset"]),
    (&["sudo"], "ugpCDhRrTtU", &["chdir", "group", "user"]),
    (
        &["time", "xargs"],
        "adEfILnoPs",
        &["format", "max-args", "max-procs", "output"],
    ),
    (
        &["npx", "uv"],
        "p",
        &["package", "project", "python", "with"],
    ),
];

/// Whether the word after `option` of `runner` belongs to it.
pub(super) fn takes_operand(runner: &str, option: &str) -> bool {
    let runner = runner.strip_suffix(".exe").unwrap_or(runner);
    let runner = match runner.strip_prefix("python") {
        Some(_) => "python",
        None => runner,
    };
    let name = option.trim_start_matches(['-', '+']);
    let short = !option.starts_with("--") && name.chars().all(|c| c.is_ascii_alphabetic());
    OPERANDS.iter().any(|(runners, letters, names)| {
        runners.contains(&runner)
            && (names.contains(&name.to_ascii_lowercase().as_str())
                || (short && name.ends_with(|last| letters.contains(last))))
    })
}
