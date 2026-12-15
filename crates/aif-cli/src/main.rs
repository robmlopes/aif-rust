//! The `aif` command.
#![forbid(unsafe_code)]

mod args;
mod commands;

use std::process::ExitCode;

fn main() -> ExitCode {
    let problem = match args::parse(std::env::args_os().skip(1)) {
        Ok(args) => match commands::run(&args) {
            Some(code) => return code,
            None => format!("unknown command or arguments: {:?}", args.words),
        },
        Err(message) => message,
    };
    eprintln!("aif: {problem}\n{}", args::USAGE);
    ExitCode::from(2)
}
