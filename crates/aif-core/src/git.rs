//! The few things `aif` asks git.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{failure, Issue};

fn git(root: &Path, args: &[&str]) -> Result<String, Box<Issue>> {
    let output = Command::new("git")
        .args(["-c", "core.quotepath=off"])
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| failure::io("git", "git", &error))?;
    if !output.status.success() {
        let cause = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let fix = "run inside a git repository";
        return Err(Box::new(failure::issue("git", None, ".", cause, fix)));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}

/// Staged files under `root`, relative to it.
pub(crate) fn staged(root: &Path) -> Result<Vec<String>, Box<Issue>> {
    let output = git(root, &["diff", "--cached", "--name-only", "--relative"])?;
    Ok(output.lines().map(String::from).collect())
}

/// Files modified, staged or untracked under `root`; `None` outside a repository.
pub(crate) fn changed(root: &Path) -> Option<Vec<String>> {
    let untracked = ["ls-files", "--others", "--exclude-standard"];
    // Without a first commit there is no HEAD: everything tracked has changed.
    let modified = git(root, &["diff", "--name-only", "--relative", "HEAD"])
        .or_else(|_| git(root, &["ls-files"]));
    let mut found: Vec<String> = [modified.ok()?, git(root, &untracked).ok()?]
        .iter()
        .flat_map(|output| output.lines().map(String::from))
        .collect();
    found.sort();
    found.dedup();
    Some(found)
}

/// The hooks directory and the path of `root` inside the repository.
pub(crate) fn hooks_location(root: &Path) -> Result<(PathBuf, String), Box<Issue>> {
    let hooks = git(root, &["rev-parse", "--git-path", "hooks"])?;
    let prefix = git(root, &["rev-parse", "--show-prefix"])?;
    // Relative answers are relative to `root`.
    Ok((root.join(hooks), prefix))
}
