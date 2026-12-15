//! Rules about what code names: forbidden modules in pure code (AIF001),
//! adapters in entry layers (AIF016) and global mutable state (AIF007).

use std::collections::HashMap;

use syn::visit::{self, Visit};

use super::{source::is_test, Findings, Layer, Project, Source};
use crate::Config;

const SHARED: [&str; 7] = [
    "Cell", "RefCell", "Mutex", "RwLock", "OnceCell", "OnceLock", "LazyLock",
];

pub(crate) fn check(source: &Source, project: &Project, config: &Config, findings: &mut Findings) {
    let mut names = Names::default();
    names.visit_file(&source.ast);
    for (path, line) in &names.paths {
        let path = resolve(path, &names.aliases);
        if source.layer == Layer::Pure {
            forbidden(source, config, &path, *line, findings);
        }
        if source.layer == Layer::Entry && !config.composition_roots.contains(&source.file) {
            adapter(source, project, &path, *line, findings);
        }
    }
    for line in names.globals {
        findings.error(source.issue(
            "lint",
            "AIF007",
            line,
            "global mutable state".to_string(),
            "pass the state as a parameter",
        ));
    }
}

fn forbidden(source: &Source, config: &Config, path: &str, line: usize, findings: &mut Findings) {
    let inside = |module: &&String| path == *module || path.starts_with(&format!("{module}::"));
    if let Some(module) = config.forbidden_modules.iter().find(inside) {
        findings.error(source.issue(
            "lint",
            "AIF001",
            line,
            format!("pure code uses `{path}` from the forbidden module `{module}`"),
            "receive the effect through a port",
        ));
    }
}

fn adapter(source: &Source, project: &Project, path: &str, line: usize, findings: &mut Findings) {
    let first = path.split("::").next().unwrap_or_default();
    let mut adapters = project.packages(Layer::Adapter);
    if adapters.any(|package| package.replace('-', "_") == first) {
        findings.error(source.issue(
            "lint",
            "AIF016",
            line,
            format!("entry layer uses the adapter `{first}`"),
            "depend on a port; wire the adapter in a file listed in composition_roots",
        ));
    }
}

/// Expands the first segment through the file's `use` declarations.
fn resolve(path: &str, aliases: &HashMap<String, String>) -> String {
    let (first, rest) = path.split_once("::").map_or((path, ""), |(a, b)| (a, b));
    match aliases.get(first) {
        Some(full) if rest.is_empty() => full.clone(),
        Some(full) => format!("{full}::{rest}"),
        None => path.to_string(),
    }
}

#[derive(Default)]
struct Names {
    paths: Vec<(String, usize)>,
    aliases: HashMap<String, String>,
    globals: Vec<usize>,
}

impl Names {
    fn import(&mut self, prefix: &str, tree: &syn::UseTree) {
        let join = |name: &syn::Ident| match prefix {
            "" => name.to_string(),
            _ if name == "self" => prefix.to_string(),
            _ => format!("{prefix}::{name}"),
        };
        match tree {
            syn::UseTree::Path(path) => self.import(&join(&path.ident), &path.tree),
            syn::UseTree::Group(group) => {
                for tree in &group.items {
                    self.import(prefix, tree);
                }
            }
            syn::UseTree::Name(name) => {
                let full = join(&name.ident);
                let short = full.rsplit("::").next().unwrap_or(&full).to_string();
                self.add(full.clone(), name.ident.span());
                if short != full {
                    self.aliases.insert(short, full);
                }
            }
            syn::UseTree::Rename(rename) => {
                let full = join(&rename.ident);
                self.add(full.clone(), rename.ident.span());
                self.aliases.insert(rename.rename.to_string(), full);
            }
            syn::UseTree::Glob(star) => self.add(prefix.to_string(), star.star_token.spans[0]),
        }
    }

    fn add(&mut self, path: String, span: proc_macro2::Span) {
        self.paths.push((path, span.start().line));
    }
}

impl<'ast> Visit<'ast> for Names {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !is_test(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.import("", &item.tree);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        if let Some(first) = path.segments.first() {
            let names: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
            self.add(names.join("::"), first.ident.span());
        }
        visit::visit_path(self, path);
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        let ty = &item.ty;
        let text = quote::quote!(#ty).to_string();
        let shared = text
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| SHARED.contains(&word) || word.starts_with("Atomic"));
        if shared || matches!(item.mutability, syn::StaticMutability::Mut(_)) {
            self.globals.push(item.static_token.span.start().line);
        }
        visit::visit_item_static(self, item);
    }

    fn visit_macro(&mut self, found: &'ast syn::Macro) {
        if found.path.is_ident("thread_local") {
            let span = found.path.segments[0].ident.span();
            self.globals.push(span.start().line);
        }
        visit::visit_macro(self, found);
    }
}
