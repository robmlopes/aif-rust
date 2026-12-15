//! Command line: `aif <command> [arguments] [flags]`.

use std::ffi::OsString;
use std::path::PathBuf;

pub const USAGE: &str = "usage: aif <command> [--json] [--root PATH]

commands:
  init [DIR]               new project [--profile web-api|cli] [--no-git] [--aif-path DIR]
  check                    agent files, intents, fmt, types, AIF rules, clippy, fuzzing, tests
                           [--changed] [--background]
  status                   result of the last check (exit 3 while running)
  stats                    summary of the run history
  upgrade [--apply]        bring AIF's files up to date
  docs                     check docs/ against the code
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
    pub changed: bool,
    pub background: bool,
    pub apply: bool,
    pub no_git: bool,
    pub profile: Option<String>,
    pub aif_path: Option<PathBuf>,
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
            Some("--changed") => args.changed = true,
            Some("--background") => args.background = true,
            Some("--apply") => args.apply = true,
            Some("--no-git") => args.no_git = true,
            Some("--from") => args.from = Some(value(&mut raw, "--from")?.into()),
            Some("--aif-path") => args.aif_path = Some(value(&mut raw, "--aif-path")?.into()),
            Some("--profile") => {
                let name = value(&mut raw, "--profile")?;
                args.profile = Some(name.to_string_lossy().into_owned());
            }
            Some("--root") => args.root = value(&mut raw, "--root")?.into(),
            Some(word) if !word.starts_with("--") => args.words.push(word.to_string()),
            _ => return Err(format!("unexpected argument {argument:?}")),
        }
    }
    allowed(&args)?;
    Ok(args)
}

fn value(raw: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<OsString, String> {
    raw.next().ok_or_else(|| format!("{flag} needs a value"))
}

/// Rejects a flag given to a command that would ignore it.
fn allowed(args: &Args) -> Result<(), String> {
    let command = args.words.first().ok_or("no command given")?;
    let flags = [
        ("fuzz", "--report", args.report),
        ("patch", "--dry-run", args.dry_run),
        ("patch", "--keep", args.keep),
        ("patch", "--from", args.from.is_some()),
        ("check", "--changed", args.changed),
        ("check", "--background", args.background),
        ("upgrade", "--apply", args.apply),
        ("init", "--no-git", args.no_git),
        ("init", "--profile", args.profile.is_some()),
        ("init", "--aif-path", args.aif_path.is_some()),
    ];
    match flags
        .iter()
        .find(|(owner, _, given)| *given && owner != command)
    {
        Some((owner, flag, _)) => Err(format!("{flag} only applies to {owner}")),
        None => Ok(()),
    }
}
