//! Errors about a file or a command, outside the compiler.

use crate::Issue;

pub(crate) fn issue(
    stage: &str,
    rule: Option<&str>,
    file: &str,
    cause: String,
    fix: &str,
) -> Issue {
    Issue {
        stage: stage.to_string(),
        rule: rule.map(String::from),
        file: Some(file.to_string()),
        cause,
        suggestion: fix.to_string(),
        ..Issue::default()
    }
}

/// For a file system operation that failed.
pub(crate) fn io(stage: &str, file: &str, error: &std::io::Error) -> Box<Issue> {
    let fix = "check that the path exists and its permissions";
    Box::new(issue(stage, None, file, error.to_string(), fix))
}
