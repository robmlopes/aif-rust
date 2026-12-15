//! Crates whose contracts passed, keyed by everything that could change that.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::rules::Project;
use crate::Config;

const FILE: &str = ".aif/cache/fuzz.json";

pub(super) struct Cache(BTreeMap<String, String>);

impl Cache {
    /// An unreadable cache only costs a new run.
    pub fn load(root: &Path) -> Self {
        let text = std::fs::read_to_string(root.join(FILE)).unwrap_or_default();
        Self(serde_json::from_str(&text).unwrap_or_default())
    }

    pub fn passed(&self, package: &str, key: &str) -> bool {
        self.0.get(package).is_some_and(|known| known == key)
    }

    pub fn record(&mut self, package: &str, key: String) {
        self.0.insert(package.to_string(), key);
    }

    pub fn save(&self, root: &Path) {
        let path = root.join(FILE);
        let written = path
            .parent()
            .map(std::fs::create_dir_all)
            .and_then(Result::ok)
            .and_then(|()| serde_json::to_string(&self.0).ok())
            .map(|text| std::fs::write(path, text));
        // Without a cache the next run just fuzzes again.
        drop(written);
    }
}

/// Hash of the crate, the project crates it uses, the manifests, the lock
/// file, the fuzz settings and the version of `aif`.
pub(super) fn key(root: &Path, config: &Config, project: &Project, package: &str) -> String {
    let mut hasher = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    config.fuzz_examples.hash(&mut hasher);
    let mut files = vec![root.join("Cargo.toml"), root.join("Cargo.lock")];
    for dir in closure(project, package) {
        collect(&root.join(dir), &mut files);
    }
    files.sort();
    for file in files {
        file.hash(&mut hasher);
        std::fs::read(&file).ok().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Dirs of the crate and of every project crate it depends on.
fn closure<'a>(project: &'a Project, package: &str) -> BTreeSet<&'a str> {
    let mut dirs = BTreeSet::new();
    let mut pending = vec![package.to_string()];
    while let Some(name) = pending.pop() {
        let Some(found) = project.crates.iter().find(|c| c.package == name) else {
            continue;
        };
        if dirs.insert(found.dir.as_str()) {
            let tables = ["dependencies", "dev-dependencies", "build-dependencies"];
            for key in tables {
                let table = found.manifest.get(key).and_then(toml::Value::as_table);
                pending.extend(table.into_iter().flat_map(|t| t.keys().cloned()));
            }
        }
    }
    dirs
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                collect(&path, files);
            }
        } else {
            files.push(path);
        }
    }
}
