//! Compiler and clippy JSON messages converted to issues.

use serde::Deserialize;

use crate::Issue;

#[derive(Deserialize)]
struct Line {
    reason: String,
    message: Option<Diagnostic>,
}

#[derive(Deserialize)]
struct Diagnostic {
    level: String,
    message: String,
    code: Option<Code>,
    #[serde(default)]
    spans: Vec<Span>,
    #[serde(default)]
    children: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    file_name: String,
    line_start: usize,
    is_primary: bool,
    suggested_replacement: Option<String>,
}

/// Errors found in `cargo --message-format=json` output, without repeats
/// (a crate is compiled both as a library and as a test).
pub fn parse(output: &str, stage: &str) -> Vec<Issue> {
    let mut issues: Vec<Issue> = Vec::new();
    let messages = output
        .lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok())
        .filter(|line| line.reason == "compiler-message")
        .filter_map(|line| line.message);
    for diagnostic in messages {
        // "aborting due to..." summaries have no location.
        if diagnostic.level != "error" || diagnostic.spans.is_empty() {
            continue;
        }
        let mut issue = convert(diagnostic, stage);
        cannot_generate(&mut issue);
        // The two compilations may word the help differently.
        let same = |known: &Issue| {
            (&known.rule, &known.file, known.line, &known.cause)
                == (&issue.rule, &issue.file, issue.line, &issue.cause)
        };
        if !issues.iter().any(same) {
            issues.push(issue);
        }
    }
    issues
}

/// A fuzz test that does not compile for lack of a generator is CON003.
fn cannot_generate(issue: &mut Issue) {
    let arbitrary = issue.rule.as_deref() == Some("E0277") && issue.cause.contains("Arbitrary");
    if arbitrary || issue.cause.starts_with("AIF_CON003") {
        issue.stage = "fuzz".to_string();
        issue.rule = Some("CON003".to_string());
        issue.suggestion =
            "derive proptest's Arbitrary for the type, or pass strategy(param = ...)".to_string();
    }
}

fn convert(diagnostic: Diagnostic, stage: &str) -> Issue {
    let span = diagnostic
        .spans
        .iter()
        .find(|span| span.is_primary)
        .or_else(|| diagnostic.spans.first());
    Issue {
        stage: stage.to_string(),
        rule: diagnostic.code.as_ref().map(|code| code.code.clone()),
        file: span.map(|span| span.file_name.replace('\\', "/")),
        line: span.map(|span| span.line_start),
        suggestion: suggestion(&diagnostic),
        cause: diagnostic.message,
        ..Issue::default()
    }
}

/// The compiler's own help, with the replacement text when it offers one;
/// otherwise its note (clippy puts the `reason` of a disallowed path there).
fn suggestion(diagnostic: &Diagnostic) -> String {
    let useful = |level: &str| {
        diagnostic.children.iter().find(|child| {
            child.level == level && !child.message.starts_with("for further information")
        })
    };
    let Some(child) = useful("help").or_else(|| useful("note")) else {
        return "see the compiler message in `cause`".to_string();
    };
    let replacement = child
        .spans
        .iter()
        .find_map(|span| span.suggested_replacement.as_deref())
        .filter(|text| !text.is_empty());
    match replacement {
        Some(text) => format!("{}: `{text}`", child.message),
        None => child.message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_an_error_once() {
        let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"mismatched types","code":{"code":"E0308"},"spans":[{"file_name":"domain/src/lib.rs","line_start":7,"is_primary":true,"suggested_replacement":null}],"children":[{"level":"help","message":"try","spans":[{"file_name":"domain/src/lib.rs","line_start":7,"is_primary":true,"suggested_replacement":".into()"}]}]}}"#;
        let issues = parse(&format!("{line}\n{line}\nnot json\n"), "types");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].rule.as_deref(), Some("E0308"));
        assert_eq!(issues[0].line, Some(7));
        assert_eq!(issues[0].suggestion, "try: `.into()`");
    }

    #[test]
    fn prefers_the_note_to_a_documentation_link() {
        let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"disallowed","code":null,"spans":[{"file_name":"a.rs","line_start":1,"is_primary":true,"suggested_replacement":null}],"children":[{"level":"note","message":"use a port","spans":[]},{"level":"help","message":"for further information visit x","spans":[]}]}}"#;
        assert_eq!(parse(line, "style")[0].suggestion, "use a port");
    }
}
