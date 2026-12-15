//! Agent instruction files, generated from `.aif/protocol.md`.

use std::path::Path;

use crate::{failure, Issue};

pub const SOURCE: &str = ".aif/protocol.md";
pub(crate) const TEMPLATE: &str = include_str!("../templates/protocol.md");
const NOTICE: &str =
    "<!-- Generated from .aif/protocol.md by `aif agents`. Do not edit by hand. -->\n\n";

/// File, what comes before the notice, what comes after it.
const TARGETS: [(&str, &str, &str); 3] = [
    (
        "AGENTS.md",
        "# Agent instructions (AIF)\n\n",
        "For any coding agent working in this repository.\n\n",
    ),
    ("CLAUDE.md", "# Agent protocol (AIF)\n\n", ""),
    (
        ".cursor/rules/aif.mdc",
        // Front matter must stay first.
        "---\ndescription: AIF agent protocol\nalwaysApply: true\n---\n\n",
        "# Agent protocol (AIF)\n\n",
    ),
];

fn render(protocol: &str) -> impl Iterator<Item = (&'static str, String)> + '_ {
    TARGETS
        .iter()
        .map(move |(name, head, tail)| (*name, format!("{head}{NOTICE}{tail}{protocol}")))
}

fn read(root: &Path) -> Result<String, Box<Issue>> {
    std::fs::read_to_string(root.join(SOURCE))
        .map_err(|error| failure::io("agents", SOURCE, &error))
}

/// AGT001: generated files that are missing or differ from the protocol.
pub(crate) fn check(root: &Path) -> Result<Vec<Issue>, Box<Issue>> {
    if !root.join(SOURCE).exists() {
        return Ok(Vec::new());
    }
    let protocol = read(root)?;
    Ok(render(&protocol)
        .filter(|(name, text)| std::fs::read_to_string(root.join(name)).ok().as_ref() != Some(text))
        .map(|(name, _)| {
            let cause = format!("{name} is missing or differs from {SOURCE}");
            failure::issue("agents", Some("AGT001"), name, cause, "run `aif agents`")
        })
        .collect())
}

/// Writes the files, creating a default protocol first if there is none.
pub fn write(root: &Path) -> Result<Vec<String>, Box<Issue>> {
    let save = |name: &str, text: &str| {
        let path = root.join(name);
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|error| failure::io("agents", name, &error))
    };
    let mut written = Vec::new();
    if !root.join(SOURCE).exists() {
        save(SOURCE, TEMPLATE)?;
        written.push(SOURCE.to_string());
    }
    for (name, text) in render(&read(root)?) {
        save(name, &text)?;
        written.push(name.to_string());
    }
    Ok(written)
}
