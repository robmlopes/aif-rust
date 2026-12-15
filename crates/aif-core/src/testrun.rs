//! Failures in the human-readable output of `cargo test`.

use serde_json::Value;

use crate::Issue;

const MARKER: &str = "AIF_CONTRACT ";

/// One issue per `---- name stdout ----` block.
pub fn parse(output: &str) -> Vec<Issue> {
    let mut blocks: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut open = false;
    for line in output.lines() {
        let name = line
            .strip_prefix("---- ")
            .and_then(|rest| rest.strip_suffix(" stdout ----"));
        if let Some(name) = name {
            blocks.push((name, Vec::new()));
            open = true;
        } else if line == "failures:" || line.starts_with("test result:") {
            open = false;
        } else if let (true, Some((_, lines))) = (open, blocks.last_mut()) {
            lines.push(line);
        }
    }
    blocks
        .into_iter()
        .map(|(name, lines)| failure(name, &lines))
        .collect()
}

fn failure(name: &str, lines: &[&str]) -> Issue {
    let mut issue = Issue {
        stage: "tests".to_string(),
        test: Some(name.to_string()),
        suggestion: "fix the code under test".to_string(),
        ..Issue::default()
    };
    // Property tests panic once per shrinking step: the last is the smallest.
    if let Some((file, line)) = lines.iter().rev().find_map(|line| location(line)) {
        issue.file = Some(file);
        issue.line = Some(line);
    }
    match lines.iter().rev().find_map(|line| violation(line)) {
        Some(found) => {
            let text = |key: &str| found.get(key).and_then(Value::as_str).map(String::from);
            issue.cause = "contract violated".to_string();
            issue.suggestion = "fix the code or the contract, never the input".to_string();
            issue.kind = text("kind");
            issue.function = text("function");
            issue.counterexample = found.get("counterexample").cloned();
        }
        None => {
            issue.cause = message(lines);
            issue.counterexample = minimal_input(lines);
        }
    }
    issue
}

/// proptest's `minimal failing input: ...`, for panics other than contracts.
fn minimal_input(lines: &[&str]) -> Option<Value> {
    const START: &str = "minimal failing input: ";
    let (at, first) = lines
        .iter()
        .enumerate()
        .find_map(|(at, line)| line.split_once(START).map(|(_, rest)| (at, rest)))?;
    let rest = lines[at + 1..]
        .iter()
        .take_while(|line| !line.trim_start().starts_with("successes:"));
    let text: Vec<&str> = std::iter::once(&first)
        .chain(rest)
        .map(|l| l.trim())
        .collect();
    Some(Value::String(text.join(" ").trim().to_string()))
}

fn violation(line: &str) -> Option<Value> {
    let (_, json) = line.split_once(MARKER)?;
    // Text may follow the JSON on the same line.
    serde_json::Deserializer::from_str(json)
        .into_iter::<Value>()
        .next()?
        .ok()
}

/// `thread 'x' (123) panicked at domain/src/lib.rs:7:5:`
fn location(line: &str) -> Option<(String, usize)> {
    let (_, place) = line.split_once(" panicked at ")?;
    let mut parts = place.trim_end_matches(':').rsplitn(3, ':');
    let (_column, row, file) = (parts.next()?, parts.next()?, parts.next()?);
    Some((file.replace('\\', "/"), row.parse().ok()?))
}

/// What follows the last panic line, up to 300 characters.
fn message(lines: &[&str]) -> String {
    let start = lines
        .iter()
        .rposition(|line| location(line).is_some())
        .map_or(0, |at| at + 1);
    let text: Vec<&str> = lines[start..]
        .iter()
        .copied()
        .filter(|line| !line.is_empty() && !line.starts_with("note: "))
        .collect();
    text.join("\n").chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_smallest_counterexample() {
        let output = "failures:\n\n---- aif_fuzz_f::contract stdout ----\n\
            thread 'a' (1) panicked at domain/src/lib.rs:7:1:\n\
            AIF_CONTRACT {\"kind\":\"postcondition\",\"function\":\"d::f\",\"counterexample\":{\"x\":\"9\"}}\n\
            thread 'a' (1) panicked at domain/src/lib.rs:7:1:\n\
            AIF_CONTRACT {\"kind\":\"postcondition\",\"function\":\"d::f\",\"counterexample\":{\"x\":\"1\"}}\n\
            \nfailures:\n    aif_fuzz_f::contract\n";
        let issues = parse(output);
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].counterexample,
            Some(serde_json::json!({"x": "1"}))
        );
        assert_eq!(issues[0].line, Some(7));
    }

    #[test]
    fn reports_the_message_of_an_ordinary_failure() {
        let output = "---- tests::adds stdout ----\n\n\
            thread 'tests::adds' panicked at src/lib.rs:3:9:\nassertion failed\n\
            note: run with `RUST_BACKTRACE=1`\n";
        assert_eq!(parse(output)[0].cause, "assertion failed");
    }
}
