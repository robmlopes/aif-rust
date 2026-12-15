//! AIF011 (pure code or ports depend on an effects layer) and AIF014
//! (dependency not allowed there), read from each `Cargo.toml`.

use toml::{Table, Value};

use super::{source::Crate, Findings, Layer, Project};
use crate::{Config, Issue};

pub(crate) fn check(project: &Project, config: &Config, findings: &mut Findings) {
    let inner = |layer| matches!(layer, Layer::Pure | Layer::Port);
    for found in project.crates.iter().filter(|c| inner(c.layer)) {
        for package in dependencies(&found.manifest, &project.workspace_dependencies) {
            let allowed = package == "aif"
                || config.third_party.contains(&package)
                || project.packages(Layer::Pure).any(|name| name == package)
                || project.packages(Layer::Port).any(|name| name == package);
            if !allowed {
                findings.error(issue(project, found, &package));
            }
        }
    }
}

/// Real package names of the normal and build dependencies.
fn dependencies(manifest: &Table, workspace: &Table) -> Vec<String> {
    let mut tables = vec![manifest];
    if let Some(targets) = manifest.get("target").and_then(Value::as_table) {
        tables.extend(targets.values().filter_map(Value::as_table));
    }
    tables
        .iter()
        .flat_map(|table| ["dependencies", "build-dependencies"].map(|key| table.get(key)))
        .filter_map(|value| value.and_then(Value::as_table))
        .flatten()
        .map(|(key, value)| {
            let inherited = value.get("workspace").is_some();
            let entry = if inherited {
                workspace.get(key)
            } else {
                Some(value)
            };
            let renamed = entry.and_then(|entry| entry.get("package"));
            renamed.and_then(Value::as_str).unwrap_or(key).to_string()
        })
        .collect()
}

fn issue(project: &Project, found: &Crate, package: &str) -> Issue {
    let effects_layer = project
        .packages(Layer::Adapter)
        .chain(project.packages(Layer::Entry))
        .any(|name| name == package);
    let (rule, cause, fix) = if effects_layer {
        (
            "AIF011",
            format!(
                "`{}` depends on the effects layer `{package}`",
                found.package
            ),
            "invert the dependency: declare a port",
        )
    } else {
        (
            "AIF014",
            format!("`{}` may not depend on `{package}`", found.package),
            "add it to third_party in aif.toml, or move the code to an adapter",
        )
    };
    Issue {
        stage: "lint".to_string(),
        rule: Some(rule.to_string()),
        file: Some(format!("{}/Cargo.toml", found.dir)),
        cause,
        suggestion: fix.to_string(),
        ..Issue::default()
    }
}
