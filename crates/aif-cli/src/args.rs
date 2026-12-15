//! Command line: `aif <command> [arguments] [flags]`.

use std::ffi::OsString;
use std::path::PathBuf;

pub const USAGE: &str = "usage: aif <command> [--json] [--root PATH]

commands:
  check                    agent files, intents, fmt, types, AIF rules, clippy, fuzzing, tests
  fix                      apply formatting and safe fixes
  fuzz [--report]          contract fuzzing only (--report: what was covered)
  index                    write .aif/index.json
  intent new ID TITLE      create an intent
  intent list              list the intents
  intent commit-msg FILE   validate a commit message and the staged files
  agents                   regenerate the agent instruction files
  hooks                    install the git hooks
  patch FILE SYMBOL        replace one definition read from stdin or --from PATH
                           [--dry-run] [--keep]
  config                   show the effective configuration";

#[derive(Debug, Default)]
pub struct Args {
    /// The command and its arguments.
    pub words: Vec<String>,
    pub json: bool,
    pub report: bool,
    pub dry_run: bool,
    pub keep: bool,
    pub from: Option<PathBuf>,
    pub root: PathBuf,
}

pub fn parse(mut raw: impl Iterator<Item = OsString>) -> Result<Args, String> {
    let mut args = Args {
        root: PathBuf::from("."),
        ..Args::default()
    };
    while let Some(argument) = raw.next() {
        match argument.to_str() {
            Some("--json") => args.json = true,
            Some("--report") => args.report = true,
            Some("--dry-run") => args.dry_run = true,
            Some("--keep") => args.keep = true,
            Some("--from") => args.from = Some(raw.next().ok_or("--from needs a path")?.into()),
            Some("--root") => args.root = raw.next().ok_or("--root needs a path")?.into(),
            Some(word) if !word.starts_with("--") => args.words.push(word.to_string()),
            _ => return Err(format!("unexpected argument {argument:?}")),
        }
    }
    let command = args.words.first().ok_or("no command given")?;
    if args.report && command != "fuzz" {
        return Err("--report only applies to fuzz".to_string());
    }
    if command != "patch" && (args.dry_run || args.keep || args.from.is_some()) {
        return Err("--dry-run, --keep and --from only apply to patch".to_string());
    }
    Ok(args)
}
