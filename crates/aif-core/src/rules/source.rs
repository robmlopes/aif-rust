//! The crates and files the rules look at.

use std::path::{Path, PathBuf};

use crate::{Config, Issue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layer {
    Pure,
    Port,
    Entry,
    /// Every other source dir: where effects are implemented.
    Adapter,
}

pub(crate) struct Crate {
    pub dir: String,
    pub layer: Layer,
    /// Package name in `Cargo.toml`.
    pub package: String,
    pub manifest: toml::Table,
}

pub(crate) struct Source {
    /// Relative to the root, with `/`.
    pub file: String,
    pub layer: Layer,
    /// Last component of the crate dir: the key in `[aif.limits]`.
    pub layer_name: String,
    pub text: String,
    pub ast: syn::File,
}

impl Source {
    pub fn parse(file: &str, layer: Layer, text: String) -> Result<Self, Box<Issue>> {
        let ast = syn::parse_file(&text)
            .map_err(|error| problem(file, format!("cannot parse: {error}"), "fix the syntax"))?;
        let layer_name = file.split('/').next().unwrap_or_default().to_string();
        Ok(Self {
            file: file.to_string(),
            layer,
            layer_name,
            text,
            ast,
        })
    }

    pub fn issue(&self, stage: &str, rule: &str, line: usize, cause: String, fix: &str) -> Issue {
        Issue {
            stage: stage.to_string(),
            rule: Some(rule.to_string()),
            file: Some(self.file.clone()),
            line: Some(line),
            cause,
            suggestion: fix.to_string(),
            ..Issue::default()
        }
    }
}

pub(crate) struct Project {
    pub crates: Vec<Crate>,
    pub sources: Vec<Source>,
    /// `[workspace.dependencies]` of the root manifest.
    pub workspace_dependencies: toml::Table,
}

impl Project {
    pub fn load(root: &Path, config: &Config) -> Result<Self, Box<Issue>> {
        let workspace = manifest(root, "Cargo.toml")?;
        let workspace_dependencies = workspace
            .get("workspace")
            .and_then(|table| table.get("dependencies"))
            .and_then(toml::Value::as_table)
            .cloned()
            .unwrap_or_default();
        let mut project = Self {
            crates: Vec::new(),
            sources: Vec::new(),
            workspace_dependencies,
        };
        for dir in config.source_dirs.iter().chain(&config.entry_dirs) {
            if project.crates.iter().all(|known| known.dir != *dir) {
                project.add(root, config, dir)?;
            }
        }
        Ok(project)
    }

    fn add(&mut self, root: &Path, config: &Config, dir: &str) -> Result<(), Box<Issue>> {
        let listed = |dirs: &[String]| dirs.iter().any(|d| d == dir);
        let layer = if listed(&config.pure_dirs) {
            Layer::Pure
        } else if listed(&config.port_dirs) {
            Layer::Port
        } else if listed(&config.entry_dirs) {
            Layer::Entry
        } else {
            Layer::Adapter
        };
        let manifest = manifest(root, &format!("{dir}/Cargo.toml"))?;
        let package = manifest
            .get("package")
            .and_then(|table| table.get("name"))
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let layer_name = dir.rsplit('/').next().unwrap_or(dir).to_string();
        for path in rust_files(&root.join(dir).join("src")) {
            let file = path.strip_prefix(root).unwrap_or(&path);
            let file = file.display().to_string().replace('\\', "/");
            let text = std::fs::read_to_string(&path)
                .map_err(|error| problem(&file, error.to_string(), "check the file"))?;
            let mut source = Source::parse(&file, layer, text)?;
            source.layer_name.clone_from(&layer_name);
            self.sources.push(source);
        }
        self.crates.push(Crate {
            dir: dir.to_string(),
            layer,
            package,
            manifest,
        });
        Ok(())
    }

    /// Package names of the crates in a layer.
    pub fn packages(&self, layer: Layer) -> impl Iterator<Item = &str> {
        self.crates
            .iter()
            .filter(move |found| found.layer == layer)
            .map(|found| found.package.as_str())
    }
}

fn problem(file: &str, cause: String, fix: &str) -> Box<Issue> {
    Box::new(Issue {
        stage: "config".to_string(),
        rule: Some("CFG001".to_string()),
        file: Some(file.to_string()),
        cause,
        suggestion: fix.to_string(),
        ..Issue::default()
    })
}

fn manifest(root: &Path, file: &str) -> Result<toml::Table, Box<Issue>> {
    let fix = "make `source_dirs` and `entry_dirs` in aif.toml point to crates";
    let text = std::fs::read_to_string(root.join(file))
        .map_err(|error| problem(file, format!("cannot read: {error}"), fix))?;
    text.parse()
        .map_err(|error| problem(file, format!("invalid TOML: {error}"), fix))
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            found.extend(rust_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// Items under `#[cfg(test)]` or `#[test]` are exempt from the rules.
pub(crate) fn is_test(item: &syn::Item) -> bool {
    let attributes = match item {
        syn::Item::Fn(found) => &found.attrs,
        syn::Item::Mod(found) => &found.attrs,
        syn::Item::Impl(found) => &found.attrs,
        syn::Item::Use(found) => &found.attrs,
        syn::Item::Struct(found) => &found.attrs,
        syn::Item::Static(found) => &found.attrs,
        syn::Item::Const(found) => &found.attrs,
        _ => return false,
    };
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("test")
            || (attribute.path().is_ident("cfg")
                && attribute
                    .parse_args::<syn::Ident>()
                    .is_ok_and(|ident| ident == "test"))
    })
}
