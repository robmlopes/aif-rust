//! Running cargo in the project.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use crate::Issue;

pub(crate) struct Run {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    /// The issue for a tool that failed without saying why in a parsable way.
    pub fn broken(&self, stage: &str, what: &str) -> Issue {
        let start = self.stderr.char_indices().rev().nth(799);
        Issue {
            stage: stage.to_string(),
            cause: format!("{what} did not run"),
            suggestion: "read `detail` and fix the project setup".to_string(),
            detail: Some(self.stderr[start.map_or(0, |(at, _)| at)..].to_string()),
            ..Issue::default()
        }
    }
}

pub(crate) fn cargo(root: &Path, args: &[&str]) -> Result<Run, Box<Issue>> {
    cargo_with(root, args, &[])
}

pub(crate) fn cargo_with(
    root: &Path,
    args: &[&str],
    variables: &[(&str, &OsStr)],
) -> Result<Run, Box<Issue>> {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(program)
        .args(args)
        .current_dir(root)
        .envs(variables.iter().copied())
        // Tests must run with contracts on, whatever the caller's shell says.
        .env_remove("AIF_CONTRACTS")
        .env("CARGO_TERM_COLOR", "never")
        .output()
        .map_err(|error| {
            Box::new(Issue {
                stage: "setup".to_string(),
                cause: format!("cannot run cargo: {error}"),
                suggestion: "install Rust and put cargo in PATH".to_string(),
                ..Issue::default()
            })
        })?;
    Ok(Run {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}
