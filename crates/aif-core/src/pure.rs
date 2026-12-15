//! The clippy run over pure crates, configured from `aif.toml`.

use std::path::Path;

use crate::rules::{Layer, Project};
use crate::tool::cargo_with;
use crate::{diagnostics, Config, Issue};

/// Clippy lint -> AIF rule.
const LINTS: [(&str, &str); 8] = [
    ("clippy::disallowed_types", "AIF001"),
    ("clippy::disallowed_methods", "AIF010"),
    ("clippy::disallowed_macros", "AIF010"),
    ("clippy::unwrap_used", "AIF004"),
    ("clippy::expect_used", "AIF004"),
    ("clippy::panic", "AIF004"),
    ("clippy::let_underscore_must_use", "AIF004"),
    ("unsafe_code", "unsafe_code"),
];

const CONFIG_DIR: &str = ".aif/cache/clippy";

/// Checks the library code of pure crates; their tests are exempt.
pub(crate) fn check(root: &Path, config: &Config) -> Result<Vec<Issue>, Box<Issue>> {
    let project = Project::load(root, config)?;
    let mut args = vec!["clippy", "--no-deps", "--message-format=json"];
    for package in project.packages(Layer::Pure) {
        args.extend(["-p", package]);
    }
    if !args.contains(&"-p") {
        return Ok(Vec::new());
    }
    args.push("--");
    for (lint, _) in LINTS {
        args.extend(["-D", lint]);
    }
    let dir = write_config(root, config)?;
    let run = cargo_with(root, &args, &[("CLIPPY_CONF_DIR", dir.as_os_str())])?;
    let mut issues = diagnostics::parse(&run.stdout, "lint");
    for issue in &mut issues {
        let code = issue.rule.as_deref();
        if let Some((_, rule)) = LINTS.iter().find(|(lint, _)| Some(*lint) == code) {
            issue.rule = Some((*rule).to_string());
        }
    }
    if issues.is_empty() && !run.success {
        issues.push(run.broken("lint", "cargo clippy"));
    }
    Ok(issues)
}

fn write_config(root: &Path, config: &Config) -> Result<std::path::PathBuf, Box<Issue>> {
    let lists = [
        ("disallowed-types", &config.forbidden_types),
        ("disallowed-methods", &config.forbidden_methods),
        ("disallowed-macros", &config.forbidden_macros),
    ];
    let mut table = toml::Table::new();
    for (key, paths) in lists {
        let values = paths.iter().cloned().map(toml::Value::String).collect();
        table.insert(key.to_string(), toml::Value::Array(values));
    }
    let failed = |error: std::io::Error| {
        Box::new(Issue {
            stage: "setup".to_string(),
            cause: format!("cannot write {CONFIG_DIR}: {error}"),
            suggestion: "check the permissions of the project".to_string(),
            ..Issue::default()
        })
    };
    let dir = root.join(CONFIG_DIR);
    std::fs::create_dir_all(&dir).map_err(failed)?;
    std::fs::write(dir.join("clippy.toml"), table.to_string()).map_err(failed)?;
    // cargo runs in `root`, so the variable needs an absolute path.
    dir.canonicalize().map_err(failed)
}
