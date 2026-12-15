//! `aif upgrade`: brings the files AIF owns up to date. Your protocol sections
//! and your values in `aif.toml` are never changed.

use std::path::Path;

use serde_json::{json, Value};

use crate::{agents, failure, hooks, scaffold, Config, Issue};

struct File {
    name: &'static str,
    old: String,
    new: String,
}

fn read(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join(name)).unwrap_or_default()
}

/// The framework's numbered rules, then the project's own `## ` sections.
fn merged_protocol(current: &str) -> String {
    let own = if current.starts_with("## ") {
        Some(0)
    } else {
        current.find("\n## ").map(|at| at + 1)
    };
    match own {
        Some(at) => format!("{}\n\n{}", agents::TEMPLATE.trim_end(), &current[at..]),
        None => agents::TEMPLATE.to_string(),
    }
}

fn gitignore(current: &str) -> String {
    let missing: Vec<&str> = scaffold::GITIGNORE
        .lines()
        .filter(|line| !current.lines().any(|have| have == *line))
        .collect();
    if missing.is_empty() {
        return current.to_string();
    }
    let separator = if current.is_empty() || current.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("{current}{separator}{}\n", missing.join("\n"))
}

/// Adds the options of the current template that the project does not set.
fn configuration(current: &str) -> String {
    let table = |text: &str| {
        let document = text.parse::<toml::Table>().unwrap_or_default();
        document.get("aif").and_then(toml::Value::as_table).cloned()
    };
    let have = table(current).unwrap_or_default();
    let block: String = table(scaffold::CONFIG)
        .unwrap_or_default()
        .iter()
        .filter(|(key, value)| !have.contains_key(*key) && !value.is_table())
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect();
    if block.is_empty() {
        return current.to_string();
    }
    let header = format!("[aif]\n# added by `aif upgrade`\n{block}");
    if current.lines().any(|line| line.trim() == "[aif]") {
        current.replacen("[aif]\n", &header, 1)
    } else {
        format!("{header}\n{current}")
    }
}

/// Reports what is out of date; with `apply`, updates it.
pub fn run(root: &Path, apply: bool) -> Result<Value, Box<Issue>> {
    // An invalid aif.toml must be fixed by hand first.
    Config::load(root)?;
    let files = [
        (agents::SOURCE, merged_protocol as fn(&str) -> String),
        (".gitignore", gitignore),
        ("aif.toml", configuration),
    ]
    .map(|(name, update)| {
        let old = read(root, name);
        let new = update(&old);
        File { name, old, new }
    });
    let mut changes: Vec<String> = files
        .iter()
        .filter(|file| file.old != file.new)
        .map(|file| file.name.to_string())
        .collect();
    let agent_files = agents::check(root)?
        .into_iter()
        .filter_map(|issue| issue.file);
    changes.extend(agent_files);
    let stale_hooks = hooks::stale(root);
    changes.extend(stale_hooks.iter().map(|name| format!("git hook {name}")));
    if apply {
        for file in files.iter().filter(|file| file.old != file.new) {
            let target = root.join(file.name);
            target
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&target, &file.new))
                .map_err(|error| failure::io("upgrade", file.name, &error))?;
        }
        agents::write(root)?;
        if !stale_hooks.is_empty() {
            hooks::install(root)?;
        }
    }
    Ok(json!({
        "ok": true,
        "applied": apply,
        "up_to_date": changes.is_empty(),
        "changes": changes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_project_sections_of_the_protocol() {
        let merged = merged_protocol("old rules\n\n## Ours\n11. keep me\n");
        assert!(merged.starts_with("1. "));
        assert!(merged.ends_with("## Ours\n11. keep me\n"));
        assert_eq!(merged_protocol(&merged), merged);
    }

    #[test]
    fn adds_only_missing_options_and_lines() {
        let updated = configuration("[aif]\nmax_file_lines = 7\n");
        assert!(updated.contains("max_file_lines = 7"));
        assert!(updated.contains("max_function_lines = 40"));
        assert_eq!(configuration(&updated), updated);
        let ignored = gitignore("mine\ntarget/");
        assert!(ignored.starts_with("mine\ntarget/\n"));
        assert_eq!(gitignore(&ignored), ignored);
    }
}
