//! `aif docs`: the documentation must agree with the code (DOC001-DOC004).
//! Only the AIF repository enables it (`docs_check`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::{failure, Config, Issue};

/// Every command of the CLI.
pub const COMMANDS: [&str; 13] = [
    "check", "fix", "fuzz", "index", "intent", "agents", "hooks", "patch", "config", "init",
    "status", "stats", "upgrade",
];
const PREFIXES: [&str; 6] = ["AIF", "CON", "INT", "AGT", "CFG", "DOC"];
const RULES: &str = "docs/lint-rules.md";

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn invalid(rule: &str, file: &str, cause: String, fix: &str) -> Issue {
    failure::issue("docs", Some(rule), file, cause, fix)
}

/// Silent for projects without a `docs/` directory.
pub fn check(root: &Path) -> Vec<Issue> {
    let mut errors = Vec::new();
    if !root.join("docs").is_dir() {
        return errors;
    }
    rules(root, &mut errors);
    options(root, &mut errors);
    commands(root, &mut errors);
    links(root, &mut errors);
    errors
}

/// Rule ids such as `AIF001` in a text, as whole words.
fn ids(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            word.len() == 6
                && PREFIXES.iter().any(|prefix| word.starts_with(prefix))
                && word[3..].chars().all(|c| c.is_ascii_digit())
        })
}

/// Ids the code can emit: those written as string literals.
fn emitted(dir: &Path, found: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                emitted(&path, found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.extend(literals(&read(&path)).map(String::from));
        }
    }
}

/// Rule ids written between quotes. Looking around each quote does not depend
/// on pairing them, which character literals and escapes would break.
fn literals(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('"').filter_map(|(at, _)| {
        let inner = text.get(at + 1..at + 7)?;
        let closed = text.as_bytes().get(at + 7) == Some(&b'"');
        (closed && ids(inner).eq([inner])).then_some(inner)
    })
}

fn rules(root: &Path, errors: &mut Vec<Issue>) {
    let mut code = BTreeSet::new();
    emitted(&root.join("crates"), &mut code);
    let text = read(&root.join(RULES));
    let documented: BTreeSet<String> = ids(&text).map(String::from).collect();
    for rule in code.difference(&documented) {
        let cause = format!("rule {rule} is emitted by the code but not documented");
        errors.push(invalid("DOC001", RULES, cause, "document it"));
    }
    for rule in documented.difference(&code) {
        let cause = format!("rule {rule} is documented but no code emits it");
        errors.push(invalid("DOC001", RULES, cause, "remove it or implement it"));
    }
}

fn options(root: &Path, errors: &mut Vec<Issue>) {
    let file = "docs/configuration.md";
    let text = read(&root.join(file));
    let serialized = serde_json::to_value(Config::default()).unwrap_or_default();
    let names = serialized
        .as_object()
        .into_iter()
        .flat_map(|map| map.keys());
    for name in names.filter(|name| !text.contains(&format!("`{name}`"))) {
        let cause = format!("config option `{name}` is not documented");
        errors.push(invalid("DOC002", file, cause, "add it to the table"));
    }
}

fn commands(root: &Path, errors: &mut Vec<Issue>) {
    let file = "docs/cli.md";
    let text = read(&root.join(file));
    for name in COMMANDS {
        let documented = [format!("`aif {name}`"), format!("`aif {name} ")];
        if !documented.iter().any(|form| text.contains(form)) {
            let cause = format!("CLI command `{name}` is not documented");
            errors.push(invalid("DOC003", file, cause, "add an entry"));
        }
    }
}

/// The text without fenced code blocks.
fn prose(text: &str) -> String {
    let mut fenced = false;
    let mut kept = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

/// GitHub's anchor for every heading.
fn anchors(text: &str) -> BTreeSet<String> {
    prose(text)
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(|line| {
            let title = line.trim_start_matches('#').trim().to_lowercase();
            title
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect()
        })
        .collect()
}

fn markdown_files(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![root.join("README.md")];
    let entries = std::fs::read_dir(root.join("docs")).into_iter().flatten();
    files.extend(entries.flatten().map(|entry| entry.path()));
    files.retain(|path| path.is_file() && path.extension().is_some_and(|e| e == "md"));
    files.sort();
    files
}

fn links(root: &Path, errors: &mut Vec<Issue>) {
    for file in markdown_files(root) {
        let name = file.strip_prefix(root).unwrap_or(&file);
        let name = name.display().to_string().replace('\\', "/");
        let text = prose(&read(&file));
        for piece in text.split("](").skip(1) {
            let target = piece.split(')').next().unwrap_or_default();
            if let Some(problem) = broken(&file, target) {
                let cause = format!("{problem}: {target}");
                errors.push(invalid("DOC004", &name, cause, "fix the path or anchor"));
            }
        }
    }
}

fn broken(file: &Path, target: &str) -> Option<&'static str> {
    if target.contains(':') {
        return None;
    }
    let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
    let destination = match file.parent() {
        Some(dir) if !path.is_empty() => dir.join(path),
        _ => file.to_path_buf(),
    };
    if !destination.exists() {
        return Some("broken link");
    }
    let markdown = destination.extension().is_some_and(|e| e == "md");
    let missing = !anchor.is_empty() && markdown && !anchors(&read(&destination)).contains(anchor);
    missing.then_some("link anchor not found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rule_ids_as_whole_words() {
        let found: Vec<&str> = ids("`AIF001`, CON002-INT006 XAIF001 AIF0011 AIFabc").collect();
        assert_eq!(found, ["AIF001", "CON002", "INT006"]);
    }

    #[test]
    fn builds_anchors_outside_code_blocks() {
        let found = anchors("## The `aif check` run\n```\n# not a heading\n```\n");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), ["the-aif-check-run"]);
    }

    #[test]
    fn finds_literals_after_a_quote_character() {
        let code = r#"split('"'); invalid("DOC001"); "AIF_CON003: no""#;
        assert_eq!(literals(code).collect::<Vec<_>>(), ["DOC001"]);
    }
}
