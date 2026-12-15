//! `.aif/index.json`: the names that exist, so nobody has to guess them.

use std::collections::BTreeMap;
use std::path::Path;

use quote::ToTokens;
use serde::Serialize;

use crate::rules::contracts::contract_of;
use crate::rules::source::is_test;
use crate::rules::Project;
use crate::{failure, Config, Issue};

pub const FILE: &str = ".aif/index.json";

#[derive(Debug, Default, Serialize)]
pub struct Symbol {
    pub kind: &'static str,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// Fields of a struct or variants of an enum.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub methods: BTreeMap<String, Symbol>,
}

/// Module path -> symbol name -> symbol.
pub type Index = BTreeMap<String, BTreeMap<String, Symbol>>;

/// Builds the index and writes it to `.aif/index.json`.
pub fn save(root: &Path, config: &Config) -> Result<Index, Box<Issue>> {
    let project = Project::load(root, config)?;
    let mut index = Index::new();
    for found in &project.crates {
        let prefix = format!("{}/src/", found.dir);
        for source in &project.sources {
            if let Some(path) = source.file.strip_prefix(&prefix) {
                let mut module = vec![found.package.replace('-', "_")];
                module.extend(crate::fuzz::modules(path));
                add(&mut index, &module.join("::"), &source.ast.items);
            }
        }
    }
    let failed = |error: std::io::Error| failure::io("index", FILE, &error);
    let text = serde_json::to_string_pretty(&index)
        .map_err(|error| failed(std::io::Error::other(error)))?;
    std::fs::create_dir_all(root.join(".aif"))
        .and_then(|()| std::fs::write(root.join(FILE), text))
        .map_err(failed)?;
    Ok(index)
}

fn add(index: &mut Index, module: &str, items: &[syn::Item]) {
    for item in items.iter().filter(|item| !is_test(item)) {
        match item {
            syn::Item::Mod(inner) => {
                if let Some((_, items)) = &inner.content {
                    add(index, &format!("{module}::{}", inner.ident), items);
                }
            }
            syn::Item::Impl(block) => methods(index, module, block),
            _ => {
                if let Some((name, mut symbol)) = describe(item) {
                    let symbols = index.entry(module.to_string()).or_default();
                    // An `impl` seen first may already hold methods.
                    let methods = symbols.remove(&name).map(|old| old.methods);
                    symbol.methods.extend(methods.unwrap_or_default());
                    symbols.insert(name, symbol);
                }
            }
        }
    }
}

fn describe(item: &syn::Item) -> Option<(String, Symbol)> {
    let (ident, attributes, symbol) = match item {
        syn::Item::Fn(f) => {
            let mut symbol = function(&f.sig, &f.attrs);
            symbol.contract = contract_of(f)
                .and_then(|found| found.meta.require_list().ok())
                .map(|list| list.tokens.to_string());
            (&f.sig.ident, &f.attrs, symbol)
        }
        syn::Item::Struct(s) => {
            let members = s.fields.iter().filter_map(|field| {
                let name = field.ident.as_ref()?;
                Some(format!("{name}: {}", text(&field.ty)))
            });
            (&s.ident, &s.attrs, typed("struct", members.collect()))
        }
        syn::Item::Enum(e) => {
            let members = e.variants.iter().map(|v| v.ident.to_string());
            (&e.ident, &e.attrs, typed("enum", members.collect()))
        }
        syn::Item::Trait(t) => (&t.ident, &t.attrs, contract_trait(t)),
        syn::Item::Const(c) => (&c.ident, &c.attrs, typed("const", Vec::new())),
        syn::Item::Static(s) => (&s.ident, &s.attrs, typed("static", Vec::new())),
        syn::Item::Type(t) => (&t.ident, &t.attrs, typed("type", Vec::new())),
        _ => return None,
    };
    let symbol = Symbol {
        line: ident.span().start().line,
        doc: doc(attributes),
        ..symbol
    };
    Some((ident.to_string(), symbol))
}

fn contract_trait(found: &syn::ItemTrait) -> Symbol {
    let mut symbol = typed("trait", Vec::new());
    for item in &found.items {
        if let syn::TraitItem::Fn(f) = item {
            let method = function(&f.sig, &f.attrs);
            symbol.methods.insert(f.sig.ident.to_string(), method);
        }
    }
    symbol
}

fn typed(kind: &'static str, members: Vec<String>) -> Symbol {
    Symbol {
        kind,
        members,
        ..Symbol::default()
    }
}

fn function(signature: &syn::Signature, attributes: &[syn::Attribute]) -> Symbol {
    Symbol {
        kind: "function",
        line: signature.ident.span().start().line,
        signature: Some(text(signature)),
        doc: doc(attributes),
        ..Symbol::default()
    }
}

fn methods(index: &mut Index, module: &str, block: &syn::ItemImpl) {
    let syn::Type::Path(path) = block.self_ty.as_ref() else {
        return;
    };
    let Some(owner) = path.path.segments.last() else {
        return;
    };
    let symbols = index.entry(module.to_string()).or_default();
    let owner = symbols
        .entry(owner.ident.to_string())
        .or_insert_with(|| typed("type", Vec::new()));
    for item in &block.items {
        if let syn::ImplItem::Fn(f) = item {
            let symbol = function(&f.sig, &f.attrs);
            owner.methods.insert(f.sig.ident.to_string(), symbol);
        }
    }
}

/// First line of the doc comment.
fn doc(attributes: &[syn::Attribute]) -> String {
    attributes
        .iter()
        .find_map(|attribute| match &attribute.meta {
            syn::Meta::NameValue(pair) if pair.path.is_ident("doc") => match &pair.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(line),
                    ..
                }) => Some(line.value().trim().to_string()),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_default()
}

/// Source-like text of a piece of syntax.
fn text(syntax: &impl ToTokens) -> String {
    let mut text = syntax.to_token_stream().to_string();
    for (spaced, tight) in [
        (" :: ", "::"),
        (" : ", ": "),
        (" ,", ","),
        (" < ", "<"),
        (" >", ">"),
        (" (", "("),
        ("( ", "("),
        (" )", ")"),
        ("& ", "&"),
    ] {
        text = text.replace(spaced, tight);
    }
    text
}
