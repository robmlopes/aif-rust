//! Loading and validation of `aif.toml`.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::num::NonZeroUsize;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Issue;

pub const FILE_NAME: &str = "aif.toml";

/// The `[aif]` table. Every key is optional; unknown keys are rejected.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Crate directories that `aif` checks.
    pub source_dirs: Vec<String>,
    /// No I/O, contracts required.
    pub pure_dirs: Vec<String>,
    /// Traits only.
    pub port_dirs: Vec<String>,
    /// Web and CLI layers: adapters only through `composition_roots`.
    pub entry_dirs: Vec<String>,
    pub composition_roots: Vec<String>,
    pub max_file_lines: NonZeroUsize,
    pub max_function_lines: NonZeroUsize,
    /// Ignore blank lines and comments when counting.
    pub count_code_lines: bool,
    /// Warn at this fraction of a limit.
    pub limit_warn_ratio: f64,
    /// Modules pure code may not name at all.
    pub forbidden_modules: Vec<String>,
    /// Type paths banned in pure code.
    pub forbidden_types: Vec<String>,
    /// Function and method paths banned in pure code.
    pub forbidden_methods: Vec<String>,
    /// Macro paths banned in pure code.
    pub forbidden_macros: Vec<String>,
    /// External crates that pure code may depend on.
    pub third_party: Vec<String>,
    /// Validate `.aif/intents/*.md`.
    pub intents: bool,
    /// Record every check in `.aif/history.jsonl`.
    pub history: bool,
    /// Compare `docs/` with the code (for the AIF repository).
    pub docs_check: bool,
    /// Property-test every contract with a postcondition.
    pub fuzz: bool,
    /// Inputs generated per contract.
    pub fuzz_examples: u32,
    /// Per-layer overrides of the size limits.
    pub limits: BTreeMap<String, Limits>,
    /// Capability trait -> effects it grants.
    pub capabilities: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub max_file_lines: Option<NonZeroUsize>,
    pub max_function_lines: Option<NonZeroUsize>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Document {
    aif: Config,
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

fn limit(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).unwrap_or(NonZeroUsize::MIN)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            source_dirs: strings(&["crates/domain", "crates/ports", "crates/adapters"]),
            pure_dirs: strings(&["crates/domain"]),
            port_dirs: strings(&["crates/ports"]),
            entry_dirs: Vec::new(),
            composition_roots: Vec::new(),
            max_file_lines: limit(200),
            max_function_lines: limit(40),
            count_code_lines: true,
            limit_warn_ratio: 0.9,
            forbidden_modules: strings(&[
                "std::fs",
                "std::net",
                "std::process",
                "std::env",
                "std::os",
            ]),
            forbidden_types: strings(&[
                "std::fs::File",
                "std::fs::OpenOptions",
                "std::net::TcpStream",
                "std::net::TcpListener",
                "std::net::UdpSocket",
                "std::process::Command",
            ]),
            forbidden_methods: strings(&[
                "std::fs::read",
                "std::fs::read_to_string",
                "std::fs::write",
                "std::fs::remove_file",
                "std::env::var",
                "std::env::args",
                "std::io::stdin",
                "std::io::stdout",
                "std::time::SystemTime::now",
                "std::time::Instant::now",
            ]),
            forbidden_macros: strings(&[
                "std::print",
                "std::println",
                "std::eprint",
                "std::eprintln",
                "std::dbg",
            ]),
            third_party: Vec::new(),
            intents: true,
            history: true,
            docs_check: false,
            fuzz: true,
            fuzz_examples: 100,
            limits: BTreeMap::new(),
            capabilities: BTreeMap::new(),
        }
    }
}

impl Config {
    /// Reads `<root>/aif.toml`.
    pub fn load(root: &Path) -> Result<Self, Box<Issue>> {
        match std::fs::read_to_string(root.join(FILE_NAME)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == ErrorKind::NotFound => Err(issue(
                None,
                format!("no {FILE_NAME} in {}", root.display()),
                "run from the project root or pass --root".to_string(),
            )),
            Err(error) => Err(issue(
                None,
                format!("cannot read {FILE_NAME}: {error}"),
                "check the file permissions and encoding (UTF-8)".to_string(),
            )),
        }
    }

    pub fn parse(text: &str) -> Result<Self, Box<Issue>> {
        let document: Document = toml::from_str(text).map_err(|error| {
            let line = error.span().map(|span| {
                let before = &text.as_bytes()[..span.start.min(text.len())];
                before.iter().filter(|byte| **byte == b'\n').count() + 1
            });
            issue(
                line,
                error.message().to_string(),
                format!("fix this entry in {FILE_NAME}"),
            )
        })?;
        let ratio = document.aif.limit_warn_ratio;
        if !(ratio > 0.0 && ratio <= 1.0) {
            return Err(issue(
                None,
                format!("limit_warn_ratio is {ratio}"),
                "use a number above 0 and at most 1".to_string(),
            ));
        }
        Ok(document.aif)
    }
}

fn issue(line: Option<usize>, cause: String, suggestion: String) -> Box<Issue> {
    Box::new(Issue {
        stage: "config".to_string(),
        rule: Some("CFG001".to_string()),
        file: Some(FILE_NAME.to_string()),
        line,
        cause,
        suggestion,
        ..Issue::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_defaults_for_missing_keys() {
        let text = "[aif]\nmax_file_lines = 300\n[aif.limits.web]\nmax_function_lines = 60\n\
                    [aif.capabilities]\nDbWrite = [\"db.write\"]\n";
        let config = Config::parse(text).expect("valid");
        assert_eq!(config.max_file_lines.get(), 300);
        assert_eq!(config.max_function_lines.get(), 40);
        assert_eq!(config.limits["web"].max_function_lines, Some(limit(60)));
        assert_eq!(config.capabilities["DbWrite"], ["db.write"]);
    }

    #[test]
    fn reports_the_line_of_an_unknown_key() {
        let error = Config::parse("[aif]\nmax_file_line = 1\n").expect_err("unknown key");
        assert_eq!(error.line, Some(2));
        assert!(error.cause.contains("max_file_line"), "{}", error.cause);
    }

    #[test]
    fn rejects_values_out_of_range() {
        assert!(Config::parse("[aif]\nmax_file_lines = 0\n").is_err());
        assert!(Config::parse("[aif]\nlimit_warn_ratio = 2.0\n").is_err());
        assert!(Config::parse("[aif]\nlimit_warn_ratio = nan\n").is_err());
    }
}
