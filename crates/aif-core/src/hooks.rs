//! `aif hooks`: pre-commit runs the check, commit-msg validates the intent.

use std::path::{Path, PathBuf};

use crate::{failure, git, Issue};

const MARKER: &str = "# installed by aif";

fn script(command: &str) -> String {
    format!(
        "#!/bin/sh\n{MARKER}\nAIF=\"${{AIF_BIN:-aif}}\"\n\
         command -v \"$AIF\" >/dev/null 2>&1 || {{\n  \
         echo \"aif not found: put it in PATH or set AIF_BIN\" >&2\n  exit 1\n}}\n\
         exec \"$AIF\" {command}\n"
    )
}

/// The hooks directory, then name and contents of each hook.
type Wanted = (PathBuf, [(&'static str, String); 2]);
fn wanted(root: &Path) -> Result<Wanted, Box<Issue>> {
    let (dir, prefix) = git::hooks_location(root)?;
    let project = if prefix.is_empty() { "." } else { &prefix };
    let project = project.replace('\'', "'\\''");
    let hooks = [
        ("pre-commit", script(&format!("check --root '{project}'"))),
        (
            "commit-msg",
            script(&format!("intent commit-msg \"$1\" --root '{project}'")),
        ),
    ];
    Ok((dir, hooks))
}

/// Hooks written by `aif` that are missing or out of date.
pub(crate) fn stale(root: &Path) -> Vec<&'static str> {
    let Ok((dir, hooks)) = wanted(root) else {
        return Vec::new();
    };
    hooks
        .into_iter()
        .filter(|(name, text)| {
            let existing = std::fs::read_to_string(dir.join(name)).ok();
            existing.is_none_or(|old| old.contains(MARKER) && old != *text)
        })
        .map(|(name, _)| name)
        .collect()
}

/// Installs both hooks, never replacing one that `aif` did not write.
pub fn install(root: &Path) -> Result<Vec<String>, Box<Issue>> {
    let (dir, hooks) = wanted(root)?;
    for (name, _) in &hooks {
        let existing = std::fs::read_to_string(dir.join(name)).ok();
        if existing.is_some_and(|text| !text.contains(MARKER)) {
            let cause = format!("a {name} hook already exists");
            let fix = "merge it by hand or remove it, then run `aif hooks` again";
            let file = dir.join(name).display().to_string();
            return Err(Box::new(failure::issue("hooks", None, &file, cause, fix)));
        }
    }
    let mut written = Vec::new();
    for (name, text) in hooks {
        let path = dir.join(name);
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, text))
            .and_then(|()| executable(&path))
            .map_err(|error| failure::io("hooks", name, &error))?;
        written.push(path.display().to_string());
    }
    Ok(written)
}

#[cfg(unix)]
fn executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
