//! Which contracts the macro fuzzes, read from the source.

use std::collections::BTreeSet;

use proc_macro2::{TokenStream, TokenTree};
use serde::Serialize;
use syn::visit::{self, Visit};

use super::PREFIX;
use crate::rules::contracts::contract_of;
use crate::rules::source::is_test;
use crate::rules::{Project, Source};
use crate::Config;

#[derive(Debug, Serialize)]
pub struct Target {
    pub package: String,
    pub module: String,
    pub function: String,
    pub status: &'static str,
    pub examples: usize,
    pub custom_strategies: Vec<String>,
    /// Name of the generated test.
    #[serde(skip)]
    pub test: String,
}

#[derive(Debug, Serialize)]
pub struct Skipped {
    pub module: String,
    pub function: String,
    pub reason: &'static str,
}

#[derive(Default)]
pub(super) struct Plan {
    pub targets: Vec<Target>,
    pub skipped: Vec<Skipped>,
}

impl Plan {
    pub fn packages(&self) -> impl Iterator<Item = &str> + use<'_> {
        let names: BTreeSet<&str> = self.targets.iter().map(|t| t.package.as_str()).collect();
        names.into_iter()
    }
}

pub(super) fn of(project: &Project, config: &Config) -> Plan {
    let mut plan = Plan::default();
    for found in &project.crates {
        let prefix = format!("{}/src/", found.dir);
        for source in &project.sources {
            let Some(path) = source.file.strip_prefix(&prefix) else {
                continue;
            };
            let mut walker = Walker {
                package: &found.package,
                modules: modules(path),
                examples: config.fuzz_examples as usize,
                plan: &mut plan,
            };
            walker.walk(source);
        }
    }
    plan
}

/// `a/mod.rs` and `a.rs` are module `a`; `lib.rs` is the crate root.
pub(crate) fn modules(path: &str) -> Vec<String> {
    let path = path.strip_suffix(".rs").unwrap_or(path);
    path.split('/')
        .filter(|part| !matches!(*part, "lib" | "main" | "mod"))
        .map(String::from)
        .collect()
}

struct Walker<'a> {
    package: &'a str,
    modules: Vec<String>,
    examples: usize,
    plan: &'a mut Plan,
}

impl Walker<'_> {
    fn walk(&mut self, source: &Source) {
        self.visit_file(&source.ast);
    }

    fn add(&mut self, item: &syn::ItemFn, tokens: &TokenStream) {
        let function = item.sig.ident.to_string();
        let mut module = vec![self.package.replace('-', "_")];
        module.extend(self.modules.clone());
        let module = module.join("::");
        let reason = if argument(tokens, "effects").is_some_and(|effects| !effects.is_empty()) {
            Some("declares effects: needs real ports, covered by tests")
        } else if argument(tokens, "ensures").is_none() {
            Some("no ensures")
        } else if item.sig.inputs.is_empty() {
            Some("no parameters")
        } else {
            None
        };
        if let Some(reason) = reason {
            self.plan.skipped.push(Skipped {
                module,
                function,
                reason,
            });
            return;
        }
        let mut test = self.modules.clone();
        test.extend([format!("{PREFIX}{function}"), "contract".to_string()]);
        self.plan.targets.push(Target {
            package: self.package.to_string(),
            module,
            status: "not run",
            examples: self.examples,
            custom_strategies: strategies(argument(tokens, "strategy")),
            test: test.join("::"),
            function,
        });
    }
}

impl<'ast> Visit<'ast> for Walker<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !is_test(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        self.modules.push(item.ident.to_string());
        visit::visit_item_mod(self, item);
        self.modules.pop();
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let list = contract_of(item).and_then(|found| found.meta.require_list().ok());
        if let Some(list) = list {
            self.add(item, &list.tokens);
        }
    }
}

/// The tokens after `key =`, or inside `key(...)`.
fn argument(tokens: &TokenStream, key: &str) -> Option<TokenStream> {
    let mut trees = tokens.clone().into_iter();
    let mut start = true;
    while let Some(tree) = trees.next() {
        if start && matches!(&tree, TokenTree::Ident(ident) if ident == key) {
            return Some(match trees.next() {
                Some(TokenTree::Group(group)) => group.stream(),
                _ => trees.collect(),
            });
        }
        start = matches!(&tree, TokenTree::Punct(punct) if punct.as_char() == ',');
    }
    None
}

/// Parameter names in `strategy(a = x, b = y)`.
fn strategies(tokens: Option<TokenStream>) -> Vec<String> {
    let mut names = Vec::new();
    let mut previous = None;
    for tree in tokens.unwrap_or_default() {
        match &tree {
            TokenTree::Punct(punct) if punct.as_char() == '=' => names.extend(previous.take()),
            TokenTree::Ident(ident) => previous = Some(ident.to_string()),
            _ => previous = None,
        }
    }
    names
}
