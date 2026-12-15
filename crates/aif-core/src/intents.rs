//! The human "why" of each task, in `.aif/intents/<id>.md`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::{failure, git, Config, Issue};

const DIR: &str = ".aif/intents";
const SECTIONS: [&str; 3] = ["Why", "Scope", "Acceptance"];
const TRAILER: &str = "Intent:";

#[derive(Debug, Serialize)]
pub struct Intent {
    pub id: String,
    pub title: String,
    pub scope: Vec<String>,
    #[serde(skip)]
    sections: BTreeMap<String, Vec<String>>,
}

fn parse(id: &str, text: &str) -> Intent {
    let mut title = String::new();
    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut current = None;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("## ") {
            current = Some(name.trim().to_string());
        } else if let (true, Some(found)) = (title.is_empty(), line.strip_prefix("# ")) {
            title = found.trim().to_string();
        } else if let (false, Some(name)) = (line.is_empty(), &current) {
            sections
                .entry(name.clone())
                .or_default()
                .push(line.to_string());
        }
    }
    let scope = sections
        .get("Scope")
        .into_iter()
        .flatten()
        .filter_map(|line| line.strip_prefix("- "))
        .map(|path| path.trim().trim_matches('`').to_string())
        .collect();
    Intent {
        id: id.to_string(),
        title,
        scope,
        sections,
    }
}

fn kebab(id: &str) -> bool {
    id.split('-').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

fn relative(id: &str) -> String {
    format!("{DIR}/{id}.md")
}

/// Every intent, sorted by id. No directory means no intents.
pub fn list(root: &Path) -> Result<Vec<Intent>, Box<Issue>> {
    let entries = match std::fs::read_dir(root.join(DIR)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failure::io("intents", DIR, &error)),
    };
    let mut found = Vec::new();
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.extension().is_some_and(|extension| extension == "md") {
            let id = path.file_stem().unwrap_or_default().to_string_lossy();
            let text = std::fs::read_to_string(&path)
                .map_err(|error| failure::io("intents", &relative(&id), &error))?;
            found.push(parse(&id, &text));
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

fn invalid(rule: &str, file: &str, cause: String, fix: &str) -> Issue {
    let mut issue = failure::issue("intents", Some(rule), file, cause, fix);
    issue.line = Some(1);
    issue
}

/// INT001-INT003, for every intent.
pub(crate) fn check(root: &Path, config: &Config) -> Result<Vec<Issue>, Box<Issue>> {
    let mut errors = Vec::new();
    if !config.intents {
        return Ok(errors);
    }
    for intent in list(root)? {
        let file = relative(&intent.id);
        if !kebab(&intent.id) {
            let cause = format!("intent id `{}` is not kebab-case", intent.id);
            errors.push(invalid(
                "INT001",
                &file,
                cause,
                "use lowercase-words-with-dashes.md",
            ));
        }
        if intent.title.is_empty() {
            let cause = "missing `# title` line".to_string();
            errors.push(invalid(
                "INT002",
                &file,
                cause,
                "start the file with `# <title>`",
            ));
        }
        for name in SECTIONS
            .iter()
            .filter(|name| !intent.sections.contains_key(**name))
        {
            let cause = format!("section `## {name}` is missing or empty");
            errors.push(invalid("INT002", &file, cause, "fill in the section"));
        }
        for path in intent
            .scope
            .iter()
            .filter(|path| !root.join(path).is_file())
        {
            let cause = format!("scope path does not exist: {path}");
            errors.push(invalid(
                "INT003",
                &file,
                cause,
                "update the intent or restore the file",
            ));
        }
    }
    Ok(errors)
}

/// Creates the file from a template and returns its path.
pub fn create(root: &Path, config: &Config, id: &str, title: &str) -> Result<String, Box<Issue>> {
    let file = relative(id);
    let refuse = |cause: String, fix| Box::new(failure::issue("intents", None, &file, cause, fix));
    if !kebab(id) {
        return Err(refuse(format!("invalid id `{id}`"), "use kebab-case"));
    }
    if root.join(&file).exists() {
        return Err(refuse(format!("{id} already exists"), "edit it instead"));
    }
    let dir = config
        .source_dirs
        .first()
        .map_or("crates/domain", String::as_str);
    let text = format!(
        "# {title}\n\n## Why\nExplain, in a sentence or two, the human reason for this task.\n\n\
         ## Scope\n- {dir}/src/lib.rs\n\n## Acceptance\n- One observable behaviour that must hold.\n"
    );
    std::fs::create_dir_all(root.join(DIR))
        .and_then(|()| std::fs::write(root.join(&file), text))
        .map_err(|error| failure::io("intents", &file, &error))?;
    Ok(file)
}

/// INT004-INT006: the trailer of a commit message and the staged files.
pub fn commit_message(root: &Path, message: &str) -> Result<Vec<Issue>, Box<Issue>> {
    let commit = "<commit-message>";
    let id = message
        .lines()
        .filter_map(|line| line.strip_prefix(TRAILER))
        .map(str::trim)
        .find(|id| !id.is_empty());
    let Some(id) = id else {
        let cause = "commit message has no `Intent: <id>` trailer".to_string();
        let fix = "add a line `Intent: <id>` (see `aif intent list`)";
        return Ok(vec![invalid("INT004", commit, cause, fix)]);
    };
    let intents = list(root)?;
    let Some(intent) = intents.iter().find(|intent| intent.id == id) else {
        let known: Vec<&str> = intents.iter().map(|intent| intent.id.as_str()).collect();
        let fix = format!("existing intents: {known:?}");
        let cause = format!("unknown intent `{id}`");
        return Ok(vec![invalid("INT005", commit, cause, &fix)]);
    };
    let staged = git::staged(root)?;
    Ok(staged
        .iter()
        .filter(|path| !exempt(path) && !intent.scope.contains(path))
        .map(|path| {
            let cause = format!("{path} changed but is not in the Scope of intent `{id}`");
            let fix = format!(
                "add it to `## Scope` in {} or split the commit",
                relative(id)
            );
            invalid("INT006", path, cause, &fix)
        })
        .collect())
}

/// Metadata (also the generated agent files), docs, tests and files at the root
/// need no scope.
fn exempt(path: &str) -> bool {
    !path.contains('/')
        || [".aif/", ".cursor/", "docs/", "tests/"]
            .iter()
            .any(|dir| path.starts_with(dir))
        || path.contains("/tests/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_title_sections_and_scope() {
        let text = "# Pay\n\n## Why\nbecause\n\n## Scope\n- `domain/src/lib.rs`\n- ports/a.rs\n";
        let intent = parse("pay", text);
        assert_eq!(intent.title, "Pay");
        assert_eq!(intent.scope, ["domain/src/lib.rs", "ports/a.rs"]);
        assert!(!intent.sections.contains_key("Acceptance"));
    }

    #[test]
    fn accepts_only_kebab_case_ids() {
        assert!(kebab("money-transfer-2"));
        for id in ["Money", "a--b", "-a", "a_b", "../x", ""] {
            assert!(!kebab(id), "{id}");
        }
    }
}
