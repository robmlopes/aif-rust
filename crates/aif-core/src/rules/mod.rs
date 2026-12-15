//! AIF rules that neither rustc nor clippy check.

pub(crate) mod contracts;
mod deps;
mod limits;
mod paths;
pub(crate) mod source;
#[cfg(test)]
mod tests;

use std::path::Path;

use crate::{Config, Issue};
pub(crate) use source::{Layer, Project, Source};

/// Errors and warnings of one run over the project.
#[derive(Default)]
pub struct Findings {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Findings {
    pub(crate) fn error(&mut self, issue: Issue) {
        self.errors.push(issue);
    }
}

pub fn analyze(root: &Path, config: &Config) -> Result<Findings, Box<Issue>> {
    let project = Project::load(root, config)?;
    let mut findings = Findings::default();
    for source in &project.sources {
        check_source(source, &project, config, &mut findings);
    }
    deps::check(&project, config, &mut findings);
    Ok(findings)
}

fn check_source(source: &Source, project: &Project, config: &Config, findings: &mut Findings) {
    limits::check(source, config, findings);
    paths::check(source, project, config, findings);
    contracts::check(source, config, findings);
}
