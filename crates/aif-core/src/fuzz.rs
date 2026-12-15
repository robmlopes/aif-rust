//! Contract fuzzing: runs the property tests the macro generates, classifies
//! failures (CON001, CON002, CON004) and caches the crates that passed.

mod cache;
mod plan;

use std::ffi::OsString;
use std::path::Path;

use serde::Serialize;

use crate::rules::Project;
use crate::tool::cargo_with;
use crate::{pipeline, testrun, Config, Issue};
pub(crate) use plan::modules;
pub use plan::{Skipped, Target};

/// Prefix of the modules the macro generates.
pub(crate) const PREFIX: &str = "aif_fuzz_";

/// What `aif fuzz --report` prints.
#[derive(Debug, Default, Serialize)]
pub struct FuzzReport {
    pub ok: bool,
    pub errors: Vec<Issue>,
    pub tested: Vec<Target>,
    pub skipped: Vec<Skipped>,
    pub summary: Summary,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub functions_fuzzed: usize,
    pub examples_run: usize,
    pub failed: usize,
    pub skipped: usize,
}

/// Fuzzes every crate with contracts; unchanged crates that passed are skipped.
pub(crate) fn check(root: &Path, config: &Config) -> Result<Vec<Issue>, Box<Issue>> {
    if !config.fuzz {
        return Ok(Vec::new());
    }
    let project = Project::load(root, config)?;
    let plan = plan::of(&project, config);
    let mut cache = cache::Cache::load(root);
    let mut errors = Vec::new();
    for package in plan.packages() {
        let key = cache::key(root, config, &project, package);
        if cache.passed(package, &key) {
            continue;
        }
        let found = run(root, config, package)?;
        if found.is_empty() {
            cache.record(package, key);
        }
        errors.extend(found);
    }
    cache.save(root);
    Ok(errors)
}

/// Runs everything, ignoring the cache, and says what was covered.
pub fn report(root: &Path) -> Result<FuzzReport, Box<Issue>> {
    let config = Config::load(root)?;
    // Code that does not compile is reported as such (or as CON003).
    let mut report = FuzzReport {
        errors: pipeline::types(root)?,
        ..FuzzReport::default()
    };
    if !report.errors.is_empty() {
        return Ok(report);
    }
    let project = Project::load(root, &config)?;
    let plan = plan::of(&project, &config);
    for package in plan.packages() {
        report.errors.extend(run(root, &config, package)?);
    }
    report.ok = report.errors.is_empty();
    report.tested = plan.targets;
    report.skipped = plan.skipped;
    let broken = report.errors.iter().any(|error| error.test.is_none());
    for target in &mut report.tested {
        let failed = report
            .errors
            .iter()
            .any(|error| error.test.as_deref() == Some(target.test.as_str()));
        target.status = match (failed, broken) {
            (true, _) => "failed",
            (false, true) => "not run",
            (false, false) => "passed",
        };
    }
    report.summary = summarise(&report);
    Ok(report)
}

fn summarise(report: &FuzzReport) -> Summary {
    let count = |status| report.tested.iter().filter(|t| t.status == status).count();
    let passed = count("passed");
    Summary {
        functions_fuzzed: passed + count("failed"),
        examples_run: report
            .tested
            .iter()
            .filter(|t| t.status == "passed")
            .map(|t| t.examples)
            .sum(),
        failed: count("failed"),
        skipped: report.skipped.len(),
    }
}

fn run(root: &Path, config: &Config, package: &str) -> Result<Vec<Issue>, Box<Issue>> {
    let examples = OsString::from(config.fuzz_examples.to_string());
    let args = ["test", "-p", package, "--no-fail-fast", PREFIX];
    let run = cargo_with(root, &args, &[("AIF_FUZZ_EXAMPLES", examples.as_os_str())])?;
    let mut issues = testrun::parse(&run.stdout);
    for issue in &mut issues {
        classify(issue);
    }
    if issues.is_empty() && !run.success {
        let mut broken = run.broken("fuzz", "the contract fuzzer");
        broken.rule = Some("CON005".to_string());
        issues.push(broken);
    }
    Ok(issues)
}

/// Turns a failed test into the CON rule it stands for.
fn classify(issue: &mut Issue) {
    let test = issue.test.clone().unwrap_or_default();
    let name = test
        .rsplit("::")
        .find_map(|part| part.strip_prefix(PREFIX))
        .unwrap_or_default();
    let own_postcondition = issue.kind.as_deref() == Some("postcondition")
        && issue
            .function
            .as_deref()
            .is_some_and(|function| function.ends_with(&format!("::{name}")));
    let (rule, suggestion) = if own_postcondition {
        (
            "CON001",
            "fix the implementation or the clause, never the input",
        )
    } else if issue.cause.contains("Too many global rejects") {
        issue.cause = "`requires` rejected almost every input".to_string();
        ("CON004", "relax `requires` or pass strategy(param = ...)")
    } else {
        ("CON002", "tighten `requires` or handle the input")
    };
    // The input is in `counterexample`; the runner's statistics add nothing.
    let first = issue.cause.lines().next().unwrap_or_default();
    issue.cause = first.trim_start_matches("Test failed: ").to_string();
    issue.stage = "fuzz".to_string();
    issue.rule = Some(rule.to_string());
    issue.suggestion = suggestion.to_string();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(function: &str, kind: Option<&str>, cause: &str) -> Option<String> {
        let mut issue = Issue {
            test: Some("a::aif_fuzz_f::contract".to_string()),
            function: Some(function.to_string()),
            kind: kind.map(String::from),
            cause: cause.to_string(),
            ..Issue::default()
        };
        classify(&mut issue);
        issue.rule
    }

    #[test]
    fn classifies_failures() {
        let own = rule("d::a::f", Some("postcondition"), "");
        assert_eq!(own.as_deref(), Some("CON001"));
        // Another function's contract broke while this one ran.
        let other = rule("d::a::g", Some("postcondition"), "");
        assert_eq!(other.as_deref(), Some("CON002"));
        let rejects = rule("d::a::f", None, "Test aborted: Too many global rejects");
        assert_eq!(rejects.as_deref(), Some("CON004"));
    }
}
