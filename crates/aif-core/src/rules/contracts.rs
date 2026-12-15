//! AIF002 (public function without a contract), AIF008 (unknown effect) and
//! AIF009 (declared effects differ from the capabilities received).

use std::collections::BTreeSet;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};

use super::{source::is_test, Findings, Layer, Source};
use crate::Config;

pub(crate) fn check(source: &Source, config: &Config, findings: &mut Findings) {
    let mut visitor = Functions {
        source,
        config,
        findings,
    };
    visitor.visit_file(&source.ast);
}

struct Functions<'a> {
    source: &'a Source,
    config: &'a Config,
    findings: &'a mut Findings,
}

impl<'ast> Visit<'ast> for Functions<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !is_test(item) {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let contract = contract_of(item);
        let line = item.sig.ident.span().start().line;
        match contract {
            Some(attribute) => self.effects(&item.sig, attribute, line),
            None => self.missing(item, line),
        }
        visit::visit_item_fn(self, item);
    }
}

/// The `#[contract]` / `#[aif::contract]` attribute of a function.
pub(crate) fn contract_of(item: &syn::ItemFn) -> Option<&syn::Attribute> {
    item.attrs.iter().find(|attribute| {
        let last = attribute.path().segments.last();
        last.is_some_and(|segment| segment.ident == "contract")
    })
}

impl Functions<'_> {
    fn missing(&mut self, item: &syn::ItemFn, line: usize) {
        let public = matches!(item.vis, syn::Visibility::Public(_));
        if public && self.source.layer == Layer::Pure {
            self.findings.error(self.source.issue(
                "lint",
                "AIF002",
                line,
                format!("public function `{}` has no contract", item.sig.ident),
                "add #[aif::contract(...)]",
            ));
        }
    }

    fn effects(&mut self, signature: &syn::Signature, attribute: &syn::Attribute, line: usize) {
        let declared = attribute
            .meta
            .require_list()
            .map(|list| declared(list.tokens.clone()))
            .unwrap_or_default();
        let mut used = BTreeSet::new();
        signature.inputs.to_tokens_into(&mut used);
        signature.generics.to_tokens_into(&mut used);
        let granted: BTreeSet<String> = self
            .config
            .capabilities
            .iter()
            .filter(|(capability, _)| used.contains(*capability))
            .flat_map(|(_, effects)| effects.clone())
            .collect();
        let known: BTreeSet<&String> = self.config.capabilities.values().flatten().collect();
        for effect in declared.iter().filter(|effect| !known.contains(effect)) {
            let cause = format!("effect `{effect}` is not in [aif.capabilities]");
            let issue = self
                .source
                .issue("effects", "AIF008", line, cause, "use a known effect");
            self.findings.error(issue);
        }
        if declared != granted {
            let cause = format!(
                "`{}` declares effects {declared:?} but its parameters grant {granted:?}",
                signature.ident
            );
            let fix = "align effects(...) with the capability parameters";
            let issue = self.source.issue("effects", "AIF009", line, cause, fix);
            self.findings.error(issue);
        }
    }
}

/// The strings inside `effects(...)`.
fn declared(tokens: TokenStream) -> BTreeSet<String> {
    let mut tokens = tokens.into_iter();
    while let Some(token) = tokens.next() {
        if matches!(&token, TokenTree::Ident(ident) if ident == "effects") {
            if let Some(TokenTree::Group(group)) = tokens.next() {
                return group
                    .stream()
                    .into_iter()
                    .filter_map(|tree| syn::parse_str::<syn::LitStr>(&tree.to_string()).ok())
                    .map(|literal| literal.value())
                    .collect();
            }
        }
    }
    BTreeSet::new()
}

/// Every identifier in a piece of syntax.
trait Identifiers {
    fn to_tokens_into(&self, found: &mut BTreeSet<String>);
}

impl<T: ToTokens> Identifiers for T {
    fn to_tokens_into(&self, found: &mut BTreeSet<String>) {
        collect(self.to_token_stream(), found);
    }
}

fn collect(tokens: TokenStream, found: &mut BTreeSet<String>) {
    for tree in tokens {
        match tree {
            TokenTree::Ident(ident) => {
                found.insert(ident.to_string());
            }
            TokenTree::Group(group) => collect(group.stream(), found),
            _ => {}
        }
    }
}
