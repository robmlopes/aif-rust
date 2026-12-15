//! Run history (`aif stats`) and the last-check snapshot (`aif status`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{failure, Issue, Report};

const HISTORY: &str = ".aif/history.jsonl";
const LAST: &str = ".aif/last-check.json";

#[derive(Debug, Serialize, Deserialize)]
struct Run {
    ts: u64,
    ok: bool,
    changed_only: bool,
    errors: usize,
    /// Rule (or stage, when there is no rule) -> how often it fired.
    rules: BTreeMap<String, usize>,
    timings: BTreeMap<String, f64>,
}

/// Appends one line for this run.
pub(crate) fn record(root: &Path, report: &Report, changed: bool) -> Result<(), Box<Issue>> {
    let mut rules = BTreeMap::new();
    for issue in &report.errors {
        let code = issue.rule.clone().unwrap_or_else(|| issue.stage.clone());
        *rules.entry(code).or_insert(0) += 1;
    }
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    let run = Run {
        ts: elapsed.map_or(0, |since| since.as_secs()),
        ok: report.ok,
        changed_only: changed,
        errors: report.errors.len(),
        rules,
        timings: report.timings.clone(),
    };
    let failed = |error: std::io::Error| failure::io("history", HISTORY, &error);
    let line = serde_json::to_string(&run).map_err(|error| failed(error.into()))?;
    create_dir(root).map_err(failed)?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join(HISTORY))
        .and_then(|mut file| writeln!(file, "{line}"))
        .map_err(failed)
}

fn create_dir(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root.join(".aif"))
}

/// Replaces the snapshot atomically, so a poller never reads half a file.
pub(crate) fn write_last(root: &Path, value: &Value) -> Result<(), Box<Issue>> {
    let target = root.join(LAST);
    let temporary = target.with_extension("tmp");
    create_dir(root)
        .and_then(|()| std::fs::write(&temporary, value.to_string()))
        .and_then(|()| std::fs::rename(&temporary, &target))
        .map_err(|error| failure::io("history", LAST, &error))
}

/// The snapshot of the last check; `status` is `running`, `done`, `died` or `none`.
pub fn status(root: &Path) -> Value {
    let found = std::fs::read_to_string(root.join(LAST))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let Some(mut value) = found else {
        return json!({"status": "none", "suggestion": "run `aif check`"});
    };
    let pid = value.get("pid").and_then(Value::as_u64);
    // Only Linux can tell here whether the process is still alive.
    let gone = pid.is_some_and(|pid| {
        Path::new("/proc").is_dir() && !Path::new(&format!("/proc/{pid}")).is_dir()
    });
    if value["status"] == "running" && gone {
        value["status"] = json!("died");
        value["suggestion"] = json!("run `aif check` in the foreground to see why");
    }
    value
}

/// Starts `aif check` detached and returns at once.
pub fn background(root: &Path, changed: bool) -> Result<Value, Box<Issue>> {
    if status(root)["status"] == "running" {
        let cause = "a check is already running".to_string();
        let fix = "wait for `aif status` to report it done";
        return Err(Box::new(failure::issue("check", None, LAST, cause, fix)));
    }
    let failed = |error: std::io::Error| failure::io("check", "aif", &error);
    let mut command = Command::new(std::env::current_exe().map_err(failed)?);
    command.arg("check").arg("--root").arg(root);
    if changed {
        command.arg("--changed");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    // Written first: the child may finish before `spawn` returns.
    write_last(root, &json!({"status": "running"}))?;
    let child = command.spawn().map_err(failed)?;
    let pid = child.id();
    if status(root)["status"] == "running" {
        write_last(root, &json!({"status": "running", "pid": pid}))?;
    }
    Ok(json!({"ok": true, "status": "running", "pid": pid, "poll": "aif status"}))
}

/// Keeps the child alive when the caller's process group is killed.
#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(not(unix))]
fn detach(_command: &mut Command) {}

fn load(root: &Path) -> Vec<Run> {
    let text = std::fs::read_to_string(root.join(HISTORY)).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Summary of the history.
pub fn stats(root: &Path) -> Value {
    summarise(&load(root))
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Failing runs before each success: 0 means the first check already passed.
fn attempts(runs: &[Run]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut failed = 0;
    for run in runs {
        if run.ok {
            found.push(failed);
            failed = 0;
        } else {
            failed += 1;
        }
    }
    found
}

fn summarise(runs: &[Run]) -> Value {
    if runs.is_empty() {
        return json!({"runs": 0, "suggestion": "run `aif check` first"});
    }
    let mut rules: BTreeMap<&str, usize> = BTreeMap::new();
    let mut stages: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for run in runs {
        for (rule, count) in &run.rules {
            *rules.entry(rule).or_insert(0) += count;
        }
        for (stage, seconds) in &run.timings {
            stages.entry(stage).or_default().push(*seconds);
        }
    }
    let mut top: Vec<(&str, usize)> = rules.into_iter().collect();
    top.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    top.truncate(10);
    let average = |values: &[f64]| round(values.iter().sum::<f64>() / values.len() as f64);
    let averages: BTreeMap<&str, f64> = stages.iter().map(|(k, v)| (*k, average(v))).collect();
    let tries = attempts(runs);
    let total: usize = tries.iter().sum();
    let passed = runs.iter().filter(|run| run.ok).count();
    json!({
        "runs": runs.len(),
        "passed": passed,
        "failed": runs.len() - passed,
        "pending_failures_since_last_ok": runs.iter().rev().take_while(|run| !run.ok).count(),
        "attempts_before_ok": {
            "samples": tries.len(),
            "average": (!tries.is_empty()).then(|| round(total as f64 / tries.len() as f64)),
            "max": tries.iter().max(),
        },
        "average_seconds_per_stage": averages,
        "top_rules": top,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_attempts_before_each_success() {
        let run = |ok| Run {
            ts: 0,
            ok,
            changed_only: false,
            errors: 0,
            rules: BTreeMap::new(),
            timings: BTreeMap::new(),
        };
        let runs = [run(false), run(false), run(true), run(true), run(false)];
        assert_eq!(attempts(&runs), [2, 0]);
        let summary = summarise(&runs);
        assert_eq!(summary["pending_failures_since_last_ok"], 1);
        assert_eq!(summary["attempts_before_ok"]["average"], 1.0);
    }
}
