//! External tools (Cargo, cargo-watch, Node.js, npm): availability checks and
//! command lines, found through `PATH` like in a terminal.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::project::plain_path;

/// A command to run: program and arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLine {
    pub program: String,
    pub args: Vec<String>,
}

impl CommandLine {
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    /// Human-readable form, for logs.
    pub fn display(&self) -> String {
        std::iter::once(self.program.as_str())
            .chain(self.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn to_command(&self, cwd: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args).current_dir(plain_path(cwd));
        command
    }
}

/// npm is a batch script on Windows (`npm.cmd`), which `Command` does not
/// resolve on its own.
pub fn npm_program() -> &'static str {
    if cfg!(windows) {
        "npm.cmd"
    } else {
        "npm"
    }
}

/// The tool answers `args` (usually `--version`) successfully.
pub fn tool_available(command: &CommandLine, cwd: &Path) -> bool {
    command
        .to_command(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Runs a command in the launcher's terminal (output shown) and fails if it fails.
pub fn run_visible(command: &CommandLine, cwd: &Path) -> Result<()> {
    let status = command
        .to_command(cwd)
        .status()
        .with_context(|| format!("Could not execute `{}`", command.display()))?;
    if !status.success() {
        bail!("`{}` failed ({status})", command.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_display_their_arguments() {
        let command = CommandLine::new("cargo", &["watch", "-x", "run"]);
        assert_eq!(command.display(), "cargo watch -x run");
    }

    #[test]
    fn missing_tools_are_reported_unavailable() {
        let missing =
            CommandLine::new("bces-dev-tool-that-does-not-exist", &["--version"]);
        assert!(!tool_available(&missing, Path::new(".")));
        assert!(run_visible(&missing, Path::new(".")).is_err());
    }

    #[test]
    fn npm_uses_the_batch_script_on_windows() {
        assert_eq!(npm_program().ends_with(".cmd"), cfg!(windows));
    }
}
