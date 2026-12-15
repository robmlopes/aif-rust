//! The `#[contract]` attribute.
#![forbid(unsafe_code)]

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens, TokenTree};
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Expr, ExprClosure, FnArg, Ident, ItemFn, LitStr, Pat, ReturnType, Token, Type};

#[derive(Default)]
struct Contract {
    requires: Option<Expr>,
    ensures: Option<ExprClosure>,
    effects: Vec<LitStr>,
    strategies: Vec<(Ident, Expr)>,
}

struct Strategy(Ident, Expr);

impl Parse for Strategy {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![=]>()?;
        Ok(Self(name, input.parse()?))
    }
}

impl Parse for Contract {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut contract = Self::default();
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            match key.to_string().as_str() {
                "requires" => {
                    input.parse::<Token![=]>()?;
                    contract.requires = Some(input.parse()?);
                }
                "ensures" => {
                    input.parse::<Token![=]>()?;
                    contract.ensures = Some(input.parse()?);
                }
                "effects" => {
                    let body;
                    syn::parenthesized!(body in input);
                    let list = Punctuated::<LitStr, Token![,]>::parse_terminated(&body)?;
                    contract.effects = list.into_iter().collect();
                }
                "strategy" => {
                    let body;
                    syn::parenthesized!(body in input);
                    let list = Punctuated::<Strategy, Token![,]>::parse_terminated(&body)?;
                    contract.strategies = list.into_iter().map(|s| (s.0, s.1)).collect();
                }
                _ => return Err(syn::Error::new(key.span(), "unknown contract argument")),
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(contract)
    }
}

#[proc_macro_attribute]
pub fn contract(attr: TokenStream, item: TokenStream) -> TokenStream {
    let contract = syn::parse_macro_input!(attr as Contract);
    let function = syn::parse_macro_input!(item as ItemFn);
    expand(&contract, function)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn parameters(function: &ItemFn) -> syn::Result<Vec<(Ident, Type)>> {
    let mut found = Vec::new();
    for argument in &function.sig.inputs {
        let FnArg::Typed(typed) = argument else {
            return Err(syn::Error::new_spanned(
                argument,
                "methods are not supported",
            ));
        };
        let Pat::Ident(pattern) = typed.pat.as_ref() else {
            return Err(syn::Error::new_spanned(
                &typed.pat,
                "use a plain parameter name",
            ));
        };
        found.push((pattern.ident.clone(), typed.ty.as_ref().clone()));
    }
    Ok(found)
}

fn mentions(tokens: Tokens, name: &Ident) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == *name,
        TokenTree::Group(group) => mentions(group.stream(), name),
        _ => false,
    })
}

fn expand(contract: &Contract, mut function: ItemFn) -> syn::Result<Tokens> {
    let params = parameters(&function)?;
    let name = function.sig.ident.to_string();
    let path = quote!(concat!(module_path!(), "::", #name));
    let result_type = match &function.sig.output {
        ReturnType::Default => quote!(()),
        ReturnType::Type(_, ty) => quote!(#ty),
    };

    let precondition = contract.requires.as_ref().map(|requires| {
        let names = params
            .iter()
            .map(|(ident, _)| ident)
            .filter(|ident| mentions(quote!(#requires), ident));
        let labels = names.clone().map(ToString::to_string);
        quote! {
            if __aif_on && !(#requires) {
                ::aif::violation("precondition", #path, ::std::collections::BTreeMap::from([
                    #((#labels, format!("{:?}", #names))),*
                ]));
            }
        }
    });

    let mut saved = Vec::new();
    let mut postcondition = Tokens::new();
    if let Some(ensures) = &contract.ensures {
        if ensures.inputs.len() != 1 {
            return Err(syn::Error::new_spanned(
                ensures,
                "ensures takes only the result",
            ));
        }
        let (result_name, body) = (&ensures.inputs[0], &ensures.body);
        let used: Vec<&Ident> = params
            .iter()
            .map(|(ident, _)| ident)
            .filter(|ident| mentions(quote!(#body), ident))
            .collect();
        let old: Vec<Ident> = used
            .iter()
            .map(|i| format_ident!("__aif_old_{i}"))
            .collect();
        let labels = used.iter().map(ToString::to_string);
        saved = used
            .iter()
            .zip(&old)
            .map(|(ident, copy)| quote!(let #copy = ::std::clone::Clone::clone(&#ident);))
            .collect();
        postcondition = quote! {
            if __aif_on {
                #(let #used = #old;)*
                let #result_name = &__aif_result;
                if !(#body) {
                    ::aif::violation("postcondition", #path, ::std::collections::BTreeMap::from([
                        #((#labels, format!("{:?}", #used)),)*
                        ("result", format!("{:?}", __aif_result)),
                    ]));
                }
            }
        };
    }

    let block = &function.block;
    let body: syn::Block = syn::parse_quote!({
        let __aif_on = ::aif::enabled();
        #precondition
        #(#saved)*
        let __aif_result: #result_type = (|| #block)();
        #postcondition
        __aif_result
    });
    *function.block = body;
    let fuzz = fuzz_test(contract, &function.sig.ident, &params);
    Ok(quote!(#function #fuzz))
}

/// Pure functions with a postcondition get a `proptest` test.
fn fuzz_test(contract: &Contract, name: &Ident, params: &[(Ident, Type)]) -> Tokens {
    if !contract.effects.is_empty() || contract.ensures.is_none() || params.is_empty() {
        return Tokens::new();
    }
    let module = Ident::new(&format!("aif_fuzz_{name}"), Span::call_site());
    let inputs = params.iter().map(|(ident, ty)| {
        match contract.strategies.iter().find(|(n, _)| n == ident) {
            Some((_, strategy)) => quote!(#ident in #strategy),
            None => quote!(#ident in ::proptest::prelude::any::<#ty>()),
        }
    });
    let names = params.iter().map(|(ident, _)| ident);
    let assume = contract
        .requires
        .as_ref()
        .map(|requires| quote!(::proptest::prop_assume!(#requires);));
    quote! {
        #[cfg(test)]
        mod #module {
            use super::*;

            ::proptest::proptest! {
                #![proptest_config(::proptest::prelude::ProptestConfig {
                    cases: 100,
                    failure_persistence: None,
                    ..::proptest::prelude::ProptestConfig::default()
                })]
                #[test]
                fn contract(#(#inputs),*) {
                    #assume
                    let _ = #name(#(#names),*);
                }
            }
        }
    }
}
