//! AIF005: code lines per file and per function. Test code does not count.

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::{source::is_test, Findings, Source};
use crate::Config;

pub(crate) fn check(source: &Source, config: &Config, findings: &mut Findings) {
    let own = config.limits.get(&source.layer_name);
    let max_file = own
        .and_then(|limits| limits.max_file_lines)
        .unwrap_or(config.max_file_lines)
        .get();
    let max_function = own
        .and_then(|limits| limits.max_function_lines)
        .unwrap_or(config.max_function_lines)
        .get();
    let code = code_lines(&source.text, config.count_code_lines);
    let mut spans = Spans::default();
    spans.visit_file(&source.ast);
    let count = |from: usize, to: usize| code.iter().filter(|l| (from..=to).contains(*l)).count();
    let tests: usize = spans.tests.iter().map(|(a, b)| count(*a, *b)).sum();
    let mut sizes = vec![("file".to_string(), 1, code.len() - tests, max_file)];
    for (name, from, to) in spans.functions {
        sizes.push((
            format!("function `{name}`"),
            from,
            count(from, to),
            max_function,
        ));
    }
    for (what, line, size, max) in sizes {
        let issue = source.issue(
            "lint",
            "AIF005",
            line,
            format!("{what} has {size} lines (limit {max})"),
            "extract part of it",
        );
        if size > max {
            findings.error(issue);
        } else if size as f64 >= max as f64 * config.limit_warn_ratio {
            findings.warnings.push(issue);
        }
    }
}

/// Numbers (from 1) of the lines that count.
fn code_lines(text: &str, only_code: bool) -> Vec<usize> {
    let mut in_comment = false;
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let comment = in_comment || line.starts_with("/*");
        if comment {
            in_comment = !line.contains("*/");
        }
        if !only_code || !(comment || line.is_empty() || line.starts_with("//")) {
            found.push(index + 1);
        }
    }
    found
}

#[derive(Default)]
struct Spans {
    functions: Vec<(String, usize, usize)>,
    tests: Vec<(usize, usize)>,
}

impl Spans {
    fn function(&mut self, signature: &syn::Signature, block: &syn::Block) {
        let from = signature.fn_token.span.start().line;
        let to = block.brace_token.span.close().end().line;
        self.functions.push((signature.ident.to_string(), from, to));
    }
}

impl<'ast> Visit<'ast> for Spans {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if is_test(item) {
            let span = item.span();
            self.tests.push((span.start().line, span.end().line));
        } else {
            visit::visit_item(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.function(&item.sig, &item.block);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function(&item.sig, &item.block);
        visit::visit_impl_item_fn(self, item);
    }
}
