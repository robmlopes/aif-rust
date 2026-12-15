//! `aif check` and `aif fix`.
//!
//! Each stage runs only if the previous one passed.

use std::path::Path;
use std::time::Instant;

use crate::tool::{cargo, Run};
use crate::{agents, diagnostics, docs, fuzz, git, history, index, intents};
use crate::{pure, rules, testrun};
use crate::{Config, Issue, Report};

struct Context<'a> {
    root: &'a Path,
    config: &'a Config,
    warnings: Vec<Issue>,
}

type Stage = fn(&mut Context) -> Result<Vec<Issue>, Box<Issue>>;

const STAGES: [(&str, Stage); 9] = [
    ("agents", |context| agents::check(context.root)),
    ("intents", |context| {
        intents::check(context.root, context.config)
    }),
    ("docs", |context| {
        Ok(if context.config.docs_check {
            docs::check(context.root)
        } else {
            Vec::new()
        })
    }),
    ("format", |context| format(context.root)),
    ("types", |context| types(context.root)),
    ("lint", lint),
    ("style", |context| clippy(context.root)),
    ("fuzz", |context| fuzz::check(context.root, context.config)),
    ("tests", |context| tests(context)),
];

/// Stages that `--changed` narrows to the files that differ from HEAD.
const NARROWED: [&str; 3] = ["format", "lint", "style"];

/// Runs the pipeline, then records the run for `aif stats` and `aif status`.
pub fn check(root: &Path, changed: bool) -> Report {
    let config = match Config::load(root) {
        Ok(config) => config,
        Err(issue) => return Report::new(vec![*issue]),
    };
    let only = if changed { git::changed(root) } else { None };
    let mut report = stages(root, &config, only.as_deref());
    report.changed_only = only;
    if let Err(issue) = remember(root, &config, &report, changed) {
        report.warnings.push(*issue);
    }
    report
}

fn remember(
    root: &Path,
    config: &Config,
    report: &Report,
    changed: bool,
) -> Result<(), Box<Issue>> {
    if config.history {
        history::record(root, report, changed)?;
    }
    let mut snapshot = serde_json::json!(report);
    snapshot["status"] = "done".into();
    history::write_last(root, &snapshot)
}

fn stages(root: &Path, config: &Config, only: Option<&[String]>) -> Report {
    let mut context = Context {
        root,
        config,
        warnings: Vec::new(),
    };
    let started = Instant::now();
    let mut report = Report::new(Vec::new());
    for (name, stage) in STAGES {
        let begun = Instant::now();
        let mut errors = stage(&mut context).unwrap_or_else(|issue| vec![*issue]);
        record(&mut report, name, begun);
        if let Some(only) = only.filter(|_| NARROWED.contains(&name)) {
            errors.retain(|issue| issue.file.as_ref().is_none_or(|file| only.contains(file)));
        }
        if !errors.is_empty() {
            report.ok = false;
            report.errors = errors;
            break;
        }
    }
    report.warnings = context.warnings;
    record(&mut report, "total", started);
    report
}

/// AIF rules: the source analysis, then clippy over the pure crates.
fn lint(context: &mut Context) -> Result<Vec<Issue>, Box<Issue>> {
    index::save(context.root, context.config)?;
    rules_of(context.root, context.config, &mut context.warnings)
}

fn rules_of(
    root: &Path,
    config: &Config,
    warnings: &mut Vec<Issue>,
) -> Result<Vec<Issue>, Box<Issue>> {
    let mut findings = rules::analyze(root, config)?;
    warnings.append(&mut findings.warnings);
    if findings.errors.is_empty() {
        return pure::check(root, config);
    }
    Ok(findings.errors)
}

/// What a patch must not break: it compiles and follows the AIF rules.
pub(crate) fn verify(root: &Path, config: &Config) -> Result<Vec<Issue>, Box<Issue>> {
    let broken = types(root)?;
    if broken.is_empty() {
        return rules_of(root, config, &mut Vec::new());
    }
    Ok(broken)
}

/// Applies formatting and clippy's safe fixes, then returns what remains.
pub fn fix(root: &Path) -> Report {
    if let Err(issue) = Config::load(root) {
        return Report::new(vec![*issue]);
    }
    let autofix = [
        "clippy",
        "--fix",
        "--allow-dirty",
        "--allow-staged",
        "--allow-no-vcs",
        "--workspace",
        "--all-targets",
    ];
    for args in [&["fmt"][..], &autofix, &["fmt"]] {
        // Failures show up in the check below, with a location.
        if let Err(issue) = cargo(root, args) {
            return Report::new(vec![*issue]);
        }
    }
    let mut errors = Vec::new();
    for stage in [format, types, clippy] {
        errors = stage(root).unwrap_or_else(|issue| vec![*issue]);
        if !errors.is_empty() {
            break;
        }
    }
    Report::new(errors)
}

fn record(report: &mut Report, name: &str, since: Instant) {
    let seconds = (since.elapsed().as_secs_f64() * 100.0).round() / 100.0;
    report.timings.insert(name.to_string(), seconds);
}

fn format(root: &Path) -> Result<Vec<Issue>, Box<Issue>> {
    let run = cargo(root, &["fmt", "--", "--check", "-l"])?;
    let prefix = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let issues: Vec<Issue> = run
        .stdout
        .lines()
        .filter(|line| line.ends_with(".rs"))
        .map(|line| {
            let file = Path::new(line);
            let file = file.strip_prefix(&prefix).unwrap_or(file);
            Issue {
                stage: "style".to_string(),
                rule: Some("format".to_string()),
                file: Some(file.display().to_string().replace('\\', "/")),
                line: Some(1),
                cause: "file is not in canonical format".to_string(),
                suggestion: "run `aif fix`".to_string(),
                ..Issue::default()
            }
        })
        .collect();
    // A syntax error stops rustfmt without listing files: `types` explains it.
    Ok(issues)
}

fn compile(run: &Run, stage: &str, what: &str) -> Vec<Issue> {
    let mut issues = diagnostics::parse(&run.stdout, stage);
    if issues.is_empty() && !run.success {
        issues.push(run.broken(stage, what));
    }
    issues
}

pub(crate) fn types(root: &Path) -> Result<Vec<Issue>, Box<Issue>> {
    let args = [
        "check",
        "--workspace",
        "--all-targets",
        "--message-format=json",
    ];
    Ok(compile(&cargo(root, &args)?, "types", "cargo check"))
}

fn clippy(root: &Path) -> Result<Vec<Issue>, Box<Issue>> {
    let args = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--message-format=json",
        "--",
        "-D",
        "warnings",
    ];
    Ok(compile(&cargo(root, &args)?, "style", "cargo clippy"))
}

fn tests(context: &Context) -> Result<Vec<Issue>, Box<Issue>> {
    let mut args = vec!["test", "--workspace", "--no-fail-fast"];
    // The generated property tests already ran in the `fuzz` stage.
    if context.config.fuzz {
        args.extend(["--", "--skip", fuzz::PREFIX]);
    }
    let run = cargo(context.root, &args)?;
    let mut issues = testrun::parse(&run.stdout);
    if issues.is_empty() && !run.success {
        issues.push(run.broken("tests", "cargo test"));
    }
    Ok(issues)
}

/// Only the contract fuzzing.
pub fn fuzz_only(root: &Path) -> Report {
    let errors = Config::load(root).and_then(|config| {
        let broken = types(root)?;
        if broken.is_empty() {
            fuzz::check(root, &config)
        } else {
            Ok(broken)
        }
    });
    Report::new(errors.unwrap_or_else(|issue| vec![*issue]))
}
