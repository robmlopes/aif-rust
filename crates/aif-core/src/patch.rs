//! `aif patch`: replace one definition, and undo it if the rules break.

use std::path::{Path, PathBuf};

use serde::Serialize;
use syn::spanned::Spanned;

use crate::{failure, pipeline, Config, Issue};

#[derive(Debug, Default, Serialize)]
pub struct Patch {
    pub ok: bool,
    pub file: String,
    pub symbol: String,
    /// First and last line of the old definition, from 1.
    pub lines_replaced: (usize, usize),
    pub diff: String,
    pub rolled_back: bool,
    pub errors: Vec<Issue>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub dry_run: bool,
    /// Keep the change even if the checks fail.
    pub keep: bool,
}

fn refuse(file: &str, cause: String, fix: &str) -> Box<Issue> {
    Box::new(failure::issue("patch", None, file, cause, fix))
}

pub fn apply(
    root: &Path,
    file: &str,
    symbol: &str,
    source: &str,
    options: Options,
) -> Result<Patch, Box<Issue>> {
    let config = Config::load(root)?;
    let target = inside(root, &config, file)?;
    let failed = |error: std::io::Error| failure::io("patch", file, &error);
    let old = std::fs::read_to_string(&target).map_err(failed)?;
    let symbol = symbol.replace("::", ".");
    let span = find(&old, &symbol)
        .map_err(|cause| refuse(file, cause, "see .aif/index.json for existing symbols"))?;
    let fix = "send one complete definition, attributes included";
    validate(source, &symbol).map_err(|cause| refuse(file, cause, fix))?;
    let new = replace(&old, span, source);
    let mut patch = Patch {
        ok: true,
        file: file.to_string(),
        symbol,
        lines_replaced: (span.0, span.1),
        diff: diff(file, &old, &new, span),
        ..Patch::default()
    };
    if options.dry_run {
        return Ok(patch);
    }
    std::fs::write(&target, &new).map_err(failed)?;
    patch.errors = pipeline::verify(root, &config).unwrap_or_else(|issue| vec![*issue]);
    patch.ok = patch.errors.is_empty();
    if !patch.ok && !options.keep {
        std::fs::write(&target, &old).map_err(failed)?;
        patch.rolled_back = true;
    }
    Ok(patch)
}

/// Only `.rs` files of the project's crates may be patched.
fn inside(root: &Path, config: &Config, file: &str) -> Result<PathBuf, Box<Issue>> {
    let fix = "patch only .rs files inside source_dirs or entry_dirs";
    let target = root
        .join(file)
        .canonicalize()
        .map_err(|error| failure::io("patch", file, &error))?;
    let mut dirs = config.source_dirs.iter().chain(&config.entry_dirs);
    let allowed = dirs.any(|dir| {
        let dir = root.join(dir).canonicalize();
        dir.is_ok_and(|dir| target.starts_with(dir))
    });
    if !allowed || target.extension().is_none_or(|extension| extension != "rs") {
        let cause = format!("{file} is not a project source file");
        return Err(refuse(file, cause, fix));
    }
    Ok(target)
}

/// First line, last line and column of the definition.
type Span = (usize, usize, usize);

fn span_of(node: &impl Spanned, attributes: &[syn::Attribute]) -> Span {
    let span = node.span();
    let start = attributes
        .first()
        .map_or_else(|| span.start(), |first| first.span().start());
    (start.line, span.end().line, start.column)
}

fn named(item: &syn::Item) -> Option<(&syn::Ident, &[syn::Attribute])> {
    match item {
        syn::Item::Fn(found) => Some((&found.sig.ident, &found.attrs)),
        syn::Item::Struct(found) => Some((&found.ident, &found.attrs)),
        syn::Item::Enum(found) => Some((&found.ident, &found.attrs)),
        syn::Item::Trait(found) => Some((&found.ident, &found.attrs)),
        _ => None,
    }
}

/// `name` at the top level, or `Type.method` in one of its `impl` blocks.
fn find(text: &str, symbol: &str) -> Result<Span, String> {
    let file =
        syn::parse_file(text).map_err(|error| format!("the file does not parse: {error}"))?;
    let found: Vec<Span> = match symbol.split_once('.') {
        Some((owner, method)) => methods(&file, owner, method),
        None => file
            .items
            .iter()
            .filter_map(|item| {
                let (ident, attributes) = named(item)?;
                (ident == symbol).then(|| span_of(item, attributes))
            })
            .collect(),
    };
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("`{symbol}` not found")),
        _ => Err(format!("`{symbol}` is defined more than once")),
    }
}

fn methods(file: &syn::File, owner: &str, method: &str) -> Vec<Span> {
    let blocks = file.items.iter().filter_map(|item| match item {
        syn::Item::Impl(block) if is_impl_of(block, owner) => Some(block),
        _ => None,
    });
    blocks
        .flat_map(|block| &block.items)
        .filter_map(|item| match item {
            syn::ImplItem::Fn(f) if f.sig.ident == method => Some(span_of(f, &f.attrs)),
            _ => None,
        })
        .collect()
}

fn is_impl_of(block: &syn::ItemImpl, owner: &str) -> bool {
    matches!(block.self_ty.as_ref(), syn::Type::Path(path)
        if path.path.segments.last().is_some_and(|last| last.ident == owner))
}

/// The new source must be exactly one definition with the same name.
fn validate(source: &str, symbol: &str) -> Result<(), String> {
    let syntax = |error: syn::Error| format!("new source does not parse: {error}");
    let (expected, found) = match symbol.split_once('.') {
        Some((_, method)) => {
            let item: syn::ImplItemFn = syn::parse_str(source).map_err(syntax)?;
            (method, item.sig.ident.to_string())
        }
        None => {
            let item: syn::Item = syn::parse_str(source).map_err(syntax)?;
            let name = named(&item).map(|(ident, _)| ident.to_string());
            (symbol, name.ok_or("new source is not a function or type")?)
        }
    };
    if expected == found {
        Ok(())
    } else {
        Err(format!(
            "new source defines `{found}`, expected `{expected}`"
        ))
    }
}

/// Swaps the lines, giving the new definition the old indentation.
fn replace(old: &str, (start, end, column): Span, source: &str) -> String {
    let source = source.trim_matches('\n').trim_end();
    let common = source
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = old.lines().collect();
    let mut result: Vec<String> = lines[..start - 1].iter().map(ToString::to_string).collect();
    result.extend(source.lines().map(|line| match line.get(common..) {
        Some(rest) if !line.trim().is_empty() => format!("{}{rest}", " ".repeat(column)),
        _ => String::new(),
    }));
    result.extend(lines[end..].iter().map(ToString::to_string));
    result.join("\n") + "\n"
}

/// One hunk: the old lines of the definition against the new ones.
fn diff(file: &str, old: &str, new: &str, (start, end, _): Span) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let removed = end - start + 1;
    let added = new.len() + removed - old.len();
    let mut text = format!("--- a/{file}\n+++ b/{file}\n");
    text += &format!("@@ -{start},{removed} +{start},{added} @@\n");
    for line in &old[start - 1..end] {
        text += &format!("-{line}\n");
    }
    for line in &new[start - 1..start - 1 + added] {
        text += &format!("+{line}\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "struct A;\n\nimpl A {\n    /// Doc.\n    fn f(&self) -> u8 {\n        1\n    }\n}\n";

    #[test]
    fn replaces_a_method_keeping_its_indentation() {
        let span = find(FILE, "A.f").expect("found");
        assert_eq!((span.0, span.1), (4, 7));
        let new = replace(FILE, span, "fn f(&self) -> u8 {\n    2\n}\n");
        let expected = "struct A;\n\nimpl A {\n    fn f(&self) -> u8 {\n        2\n    }\n}\n";
        assert_eq!(new, expected);
    }

    #[test]
    fn accepts_only_the_same_single_definition() {
        assert!(validate("fn f() {}", "f").is_ok());
        assert!(validate("fn g() {}", "f").is_err());
        assert!(validate("fn f() {} fn g() {}", "f").is_err());
        assert!(find(FILE, "missing").is_err());
    }
}
