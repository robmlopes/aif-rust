//! What each command does and prints.

use std::io::Read;
use std::process::ExitCode;

use aif_core::scaffold::{self, Profile};
use aif_core::{agents, docs, fuzz, history, hooks, index, intents, patch, pipeline, upgrade};
use aif_core::{Config, Issue, Report};
use serde_json::{json, Value};

use crate::args::Args;

/// `None` when the words do not name a command.
pub fn run(args: &Args) -> Option<ExitCode> {
    let words: Vec<&str> = args.words.iter().map(String::as_str).collect();
    let code = match words.as_slice() {
        ["check"] if args.background => data(args, history::background(&args.root, args.changed)),
        ["check"] => finish(&pipeline::check(&args.root, args.changed), args.json),
        ["status"] => last_check(args),
        ["stats"] => print_json(&history::stats(&args.root)),
        ["upgrade"] => data(args, upgrade::run(&args.root, args.apply)),
        ["docs"] => finish(&Report::new(docs::check(&args.root)), args.json),
        ["init"] => init(args, "."),
        ["init", dir] => init(args, dir),
        ["fix"] => finish(&pipeline::fix(&args.root), args.json),
        ["fuzz"] if args.report => fuzz_report(args),
        ["fuzz"] => finish(&pipeline::fuzz_only(&args.root), args.json),
        // Data commands: the output is always JSON.
        ["config"] => data(args, Config::load(&args.root)),
        ["index"] => data(args, write_index(args)),
        ["intent", "list"] => data(args, intents::list(&args.root)),
        ["intent", "new", id, title @ ..] if !title.is_empty() => {
            data(args, new_intent(args, id, &title.join(" ")))
        }
        ["intent", "commit-msg", file] => finish(&commit_message(args, file), args.json),
        ["agents"] => data(args, agents::write(&args.root).map(written)),
        ["hooks"] => data(args, hooks::install(&args.root).map(written)),
        ["patch", file, symbol] => apply_patch(args, file, symbol),
        _ => return None,
    };
    Some(code)
}

fn print_json(value: &impl serde::Serialize) -> ExitCode {
    match serde_json::to_string_pretty(value) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("aif: cannot serialize the output: {error}");
            ExitCode::FAILURE
        }
    }
}

fn status(ok: bool, printed: ExitCode) -> ExitCode {
    if ok {
        printed
    } else {
        ExitCode::FAILURE
    }
}

fn finish(report: &Report, json: bool) -> ExitCode {
    if json {
        return status(report.ok, print_json(report));
    }
    for issue in &report.errors {
        eprintln!("{issue}");
    }
    for issue in &report.warnings {
        eprintln!("warning: {issue}");
    }
    if report.ok {
        println!("ok");
    }
    status(report.ok, ExitCode::SUCCESS)
}

fn fail(args: &Args, issue: Box<Issue>) -> ExitCode {
    finish(&Report::new(vec![*issue]), args.json)
}

fn data<T: serde::Serialize>(args: &Args, result: Result<T, Box<Issue>>) -> ExitCode {
    match result {
        Ok(value) => print_json(&value),
        Err(issue) => fail(args, issue),
    }
}

fn written(files: Vec<String>) -> Value {
    json!({ "ok": true, "written": files })
}

fn write_index(args: &Args) -> Result<Value, Box<Issue>> {
    let found = index::save(&args.root, &Config::load(&args.root)?)?;
    Ok(json!({ "ok": true, "file": index::FILE, "modules": found.len() }))
}

fn new_intent(args: &Args, id: &str, title: &str) -> Result<Value, Box<Issue>> {
    let file = intents::create(&args.root, &Config::load(&args.root)?, id, title)?;
    Ok(json!({ "ok": true, "file": file }))
}

/// The message file is given relative to where git runs the hook, not `--root`.
fn commit_message(args: &Args, file: &str) -> Report {
    let errors = std::fs::read_to_string(file)
        .map_err(|error| {
            Box::new(Issue {
                stage: "intents".to_string(),
                file: Some(file.to_string()),
                cause: format!("cannot read the commit message: {error}"),
                suggestion: "pass the path git gives to commit-msg".to_string(),
                ..Issue::default()
            })
        })
        .and_then(|message| intents::commit_message(&args.root, &message));
    Report::new(errors.unwrap_or_else(|issue| vec![*issue]))
}

fn apply_patch(args: &Args, file: &str, symbol: &str) -> ExitCode {
    let mut source = String::new();
    let read = match &args.from {
        Some(path) => std::fs::read_to_string(path).map(|text| source = text),
        None => std::io::stdin().read_to_string(&mut source).map(drop),
    };
    if let Err(error) = read {
        eprintln!("aif: cannot read the new source: {error}");
        return ExitCode::from(2);
    }
    let options = patch::Options {
        dry_run: args.dry_run,
        keep: args.keep,
    };
    match patch::apply(&args.root, file, symbol, &source, options) {
        Ok(done) => status(done.ok, print_json(&done)),
        Err(issue) => fail(args, issue),
    }
}

/// Exit 0 when the last check passed, 3 while one runs, 1 otherwise.
fn last_check(args: &Args) -> ExitCode {
    let value = history::status(&args.root);
    let printed = print_json(&value);
    if value["status"] == "running" {
        return ExitCode::from(3);
    }
    status(value["ok"] == true, printed)
}

fn init(args: &Args, dir: &str) -> ExitCode {
    let profile = match args
        .profile
        .as_deref()
        .map(|name| (name, Profile::parse(name)))
    {
        Some((name, None)) => {
            eprintln!("aif: unknown profile {name:?} (web-api or cli)");
            return ExitCode::from(2);
        }
        found => found.and_then(|(_, profile)| profile),
    };
    let options = scaffold::Options {
        profile,
        no_git: args.no_git,
        aif_path: args.aif_path.clone(),
    };
    data(args, scaffold::init(&args.root.join(dir), &options))
}

/// The report is data: always JSON.
fn fuzz_report(args: &Args) -> ExitCode {
    match fuzz::report(&args.root) {
        Ok(report) => status(report.ok, print_json(&report)),
        Err(issue) => fail(args, issue),
    }
}
