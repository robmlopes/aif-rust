//! The structured output every command returns.

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
use serde_json::Value;

/// One problem found, in the same shape the Python AIF emits.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Issue {
    pub stage: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub cause: String,
    pub suggestion: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// `precondition` or `postcondition`, for contract violations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counterexample: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Result of a command. Warnings never make it fail.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub ok: bool,
    pub errors: Vec<Issue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Issue>,
    /// Seconds per stage.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub timings: BTreeMap<String, f64>,
    /// With `--changed`: the files that style and lint looked at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_only: Option<Vec<String>>,
}

impl Report {
    pub fn new(errors: Vec<Issue>) -> Self {
        Self {
            ok: errors.is_empty(),
            errors,
            warnings: Vec::new(),
            timings: BTreeMap::new(),
            changed_only: None,
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}:")?;
            if let Some(line) = self.line {
                write!(f, "{line}:")?;
            }
            write!(f, " ")?;
        }
        let code = self.rule.as_deref().unwrap_or(&self.stage);
        write!(f, "[{code}] {} ({})", self.cause, self.suggestion)
    }
}
