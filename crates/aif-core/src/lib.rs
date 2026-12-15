//! Everything the `aif` command does.
#![forbid(unsafe_code)]

pub mod agents;
pub mod config;
pub mod diagnostics;
pub mod docs;
mod failure;
pub mod fuzz;
mod git;
pub mod history;
pub mod hooks;
pub mod index;
pub mod intents;
pub mod patch;
pub mod pipeline;
mod pure;
pub mod report;
pub mod rules;
pub mod scaffold;
pub mod testrun;
mod tool;
pub mod upgrade;

pub use config::Config;
pub use report::{Issue, Report};
