//! The test tier: the project's suite, as the kit's test tier runs it.

use lunarlight_doctor::Report;

use crate::Tools;
use crate::checks::commanded;

/// The command the test tier runs where the project names none of its own:
/// the default of the kit's Rust workflow.
pub const SUITE: &str = "cargo test --workspace --all-features --locked";

/// What the test tier runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    /// The project's commands, each run by `sh -c`, whatever the one
    /// before it said: [`SUITE`] where the project names none.
    pub commands: Vec<String>,
}

impl Default for Test {
    fn default() -> Self {
        Self {
            commands: vec![SUITE.to_owned()],
        }
    }
}

/// The test tier over the project `tools` run in: each command, whatever
/// the one before it found.
#[must_use]
pub fn test(tools: &Tools, test: &Test) -> Report {
    let mut report = Report::new("lunarlight-check test");
    for command in &test.commands {
        report.push("command", command.as_str(), commanded(tools, command, &[]));
    }
    report
}
