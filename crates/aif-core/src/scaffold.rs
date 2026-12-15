//! `aif init`: a new project that passes `aif check` from the first commit.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::{agents, failure, hooks, Issue};

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!("../templates/project/", $name))
    };
}

pub(crate) const CONFIG: &str = template!("aif.toml");
pub(crate) const GITIGNORE: &str = template!("gitignore");

/// Project path -> contents.
const BASE: [(&str, &str); 10] = [
    ("Cargo.toml", template!("workspace.toml")),
    ("aif.toml", CONFIG),
    (".gitignore", GITIGNORE),
    (".aif/intents/bootstrap.md", template!("bootstrap.md")),
    ("crates/domain/Cargo.toml", template!("domain.toml")),
    ("crates/domain/src/lib.rs", template!("domain.rs")),
    ("crates/ports/Cargo.toml", template!("ports.toml")),
    ("crates/ports/src/lib.rs", template!("ports.rs")),
    ("crates/adapters/Cargo.toml", template!("adapters.toml")),
    ("crates/adapters/src/lib.rs", template!("adapters.rs")),
];

#[derive(Debug, Clone, Copy)]
pub enum Profile {
    WebApi,
    Cli,
}

impl Profile {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "web-api" => Some(Self::WebApi),
            "cli" => Some(Self::Cli),
            _ => None,
        }
    }

    fn layer(self) -> &'static str {
        match self {
            Self::WebApi => "web",
            Self::Cli => "cli",
        }
    }

    fn files(self) -> [(&'static str, &'static str); 3] {
        match self {
            Self::WebApi => [
                ("crates/web/Cargo.toml", template!("web.toml")),
                ("crates/web/src/lib.rs", template!("web-lib.rs")),
                ("crates/web/src/main.rs", template!("web-main.rs")),
            ],
            Self::Cli => [
                ("crates/cli/Cargo.toml", template!("cli.toml")),
                ("crates/cli/src/lib.rs", template!("cli-lib.rs")),
                ("crates/cli/src/main.rs", template!("cli-main.rs")),
            ],
        }
    }
}

#[derive(Debug, Default)]
pub struct Options {
    pub profile: Option<Profile>,
    pub no_git: bool,
    /// Directory of the `aif` crate; the one this binary was built from by default.
    pub aif_path: Option<PathBuf>,
}

fn refuse(cause: String, fix: &str) -> Box<Issue> {
    Box::new(failure::issue("init", None, ".", cause, fix))
}

/// The `aif` crate is not published: the project depends on it by path.
fn aif_crate(options: &Options) -> Result<String, Box<Issue>> {
    let built_from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../aif");
    let path = options.aif_path.clone().unwrap_or(built_from);
    let found = path
        .canonicalize()
        .ok()
        .filter(|p| p.join("Cargo.toml").is_file());
    let Some(found) = found else {
        let cause = format!("no aif crate at {}", path.display());
        return Err(refuse(cause, "pass --aif-path <dir of crates/aif>"));
    };
    Ok(found.display().to_string().replace('\\', "/"))
}

fn files(aif: &str, name: &str, profile: Option<Profile>) -> Vec<(String, String)> {
    let mut files: Vec<(&str, &str)> = BASE.to_vec();
    if let Some(profile) = profile {
        files.extend(profile.files());
    }
    let mut scope: Vec<&str> = files
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| path.starts_with("crates/"))
        .collect();
    scope.sort_unstable();
    let scope: String = scope.iter().map(|path| format!("- {path}\n")).collect();
    // Escaped for a TOML basic string.
    let aif = aif.replace('"', "\\\"");
    files
        .into_iter()
        .map(|(path, text)| {
            let mut text = text
                .replace("{aif}", &aif)
                .replace("{name}", name)
                .replace("- {scope}\n", &scope);
            if path == "aif.toml" {
                text = configured(&text, profile);
            }
            (path.to_string(), text)
        })
        .collect()
}

/// Adds the entry layer of a profile to `aif.toml`.
fn configured(base: &str, profile: Option<Profile>) -> String {
    let Some(layer) = profile.map(Profile::layer) else {
        return base.to_string();
    };
    let keys = format!(
        "[aif]\nentry_dirs = [\"crates/{layer}\"]\n\
         composition_roots = [\"crates/{layer}/src/main.rs\"]\n"
    );
    let limits = format!("\n[aif.limits.{layer}]\nmax_function_lines = 60\n");
    base.replacen("[aif]\n", &keys, 1) + &limits
}

/// A crate name made from the directory name.
fn project_name(root: &Path) -> String {
    let name = root.canonicalize().ok();
    let name = name
        .as_deref()
        .and_then(Path::file_name)
        .unwrap_or_default();
    let cleaned: String = name
        .to_string_lossy()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let cleaned = cleaned.trim_matches('-');
    if cleaned.starts_with(|c: char| c.is_ascii_alphabetic()) {
        cleaned.to_string()
    } else {
        "app".to_string()
    }
}

/// Never overwrites a file; refuses a directory that is already a project.
pub fn init(root: &Path, options: &Options) -> Result<Value, Box<Issue>> {
    if root.join("aif.toml").exists() {
        let cause = format!("{} already has an aif.toml", root.display());
        return Err(refuse(cause, "use `aif check`"));
    }
    let aif = aif_crate(options)?;
    let failed = |file: &str, error: std::io::Error| failure::io("init", file, &error);
    std::fs::create_dir_all(root).map_err(|error| failed(".", error))?;
    let mut written = Vec::new();
    for (path, text) in files(&aif, &project_name(root), options.profile) {
        let target = root.join(&path);
        if target.exists() {
            continue;
        }
        target
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&target, text))
            .map_err(|error| failed(&path, error))?;
        written.push(path);
    }
    written.extend(agents::write(root)?);
    written.sort();
    let installed = !options.no_git && install_git(root)?;
    Ok(json!({
        "ok": true,
        "written": written,
        "git_hooks_installed": installed,
        "next": ["aif check", "aif intent new <id> <title>"],
    }))
}

/// `git init` when needed, then the hooks. `false` when git is not available.
fn install_git(root: &Path) -> Result<bool, Box<Issue>> {
    let git = |args: &[&str]| {
        let run = Command::new("git").args(args).current_dir(root).output();
        run.is_ok_and(|output| output.status.success())
    };
    if !git(&["rev-parse", "--git-dir"]) && !git(&["init", "-q", "-b", "main"]) {
        return Ok(false);
    }
    hooks::install(root)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn every_template_placeholder_is_filled() {
        for profile in [None, Some(Profile::WebApi), Some(Profile::Cli)] {
            for (path, text) in files("/x/aif", "demo", profile) {
                for placeholder in ["{aif}", "{name}", "{scope}"] {
                    assert!(!text.contains(placeholder), "{path}: {placeholder}");
                }
                if path == "aif.toml" {
                    Config::parse(&text).expect("valid configuration");
                }
            }
        }
    }
}
