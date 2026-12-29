//! The mutants tier: every mutant of a change caught by the tests, as the
//! kit's mutants tier takes the mutants of a pull request.

use std::ffi::OsStr;

use lunarlight_doctor::{Finding, Report};

use crate::checks::{Tool, failed, missing, unfit};
use crate::kit::Kit;
use crate::output::shown;
use crate::{Manifest, Tools};

/// The command the mutants tier runs where the project names none: the
/// default of the kit's Rust workflow, to which the change's scope is
/// handed.
pub const MUTATE: [&str; 5] = [
    "cargo",
    "mutants",
    "--workspace",
    "--no-shuffle",
    "--in-place",
];

/// What the mutants tier mutates, and by what command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutants {
    /// The commit the change starts where it parts from it, as a pull
    /// request's starts where it parts from its base; or nothing, for
    /// every mutant.
    pub base: Option<String>,
    /// The cargo-mutants command, its words, to which the change's scope
    /// is handed: [`MUTATE`] where the project names none.
    pub command: Vec<String>,
}

impl Default for Mutants {
    fn default() -> Self {
        Self {
            base: None,
            command: MUTATE.iter().map(|word| (*word).to_owned()).collect(),
        }
    }
}

const CARGO_MUTANTS: Tool = Tool {
    name: "cargo-mutants",
    version: &["cargo", "mutants", "--version"],
    title: "Mutants",
    holds: "the tests catch every mutant taken",
    broken: "a mutant the tests do not catch survives",
    means: "a change to the code that no test notices is code no test holds to what it \
            should do, or the suite fails or times out unmutated",
    todo: "write a test that catches each mutant named, or remove the code it mutates",
};

/// The mutants tier over the project `tools` run in, with the kit's
/// scripts in `kit`: the command run by `kit-mutants.sh`, which hands it
/// the change since where HEAD parts from the base as cargo-mutants'
/// `--in-diff`, or nothing for every mutant, and runs it with each test
/// held to a bound of memory (`bounded.sh`). cargo-mutants is held to its
/// pin first, and what it missed is named.
#[must_use]
pub fn mutants(tools: &Tools, manifest: &Manifest, kit: &Kit, mutants: &Mutants) -> Report {
    let mut report = Report::new("lunarlight-check mutants");
    report.push(CARGO_MUTANTS.name, CARGO_MUTANTS.title, {
        unfit(tools, manifest, &CARGO_MUTANTS).unwrap_or_else(|| mutated(tools, kit, mutants))
    });
    report
}

/// What the tests made of the mutants taken.
fn mutated(tools: &Tools, kit: &Kit, mutants: &Mutants) -> Finding {
    let script = kit.script("kit-mutants.sh");
    let arguments: Vec<&OsStr> = std::iter::once(script.as_os_str())
        .chain(mutants.command.iter().map(OsStr::new))
        .collect();
    let (event, base) = match &mutants.base {
        Some(base) => ("pull_request", base.as_str()),
        None => ("", ""),
    };
    let with = [
        ("EVENT", OsStr::new(event)),
        ("BASE", OsStr::new(base)),
        // A shard's selection, which the kit's workflow hands a shard, is
        // none of this run's.
        ("MUTANTS_SELECTED", OsStr::new("")),
        // kit-diff.sh writes the change's diff there, which goes with the
        // kit when the run is done.
        ("RUNNER_TEMP", kit.directory().as_os_str()),
    ];
    match tools.run_with("bash", &arguments, &with) {
        None => missing("bash", CARGO_MUTANTS.title),
        Some(ran) if ran.passed() => Finding::ok(CARGO_MUTANTS.holds),
        Some(ran) => {
            let finding = failed(
                Finding::fail(
                    CARGO_MUTANTS.broken,
                    CARGO_MUTANTS.means,
                    CARGO_MUTANTS.todo,
                ),
                &ran,
            );
            ["missed", "timeout"]
                .into_iter()
                .fold(finding, |finding, outcome| {
                    let file = tools
                        .directory()
                        .join("mutants.out")
                        .join(format!("{outcome}.txt"));
                    match std::fs::read_to_string(file) {
                        Ok(named) if !named.trim().is_empty() => {
                            finding.shown(outcome, shown(&named, ""))
                        }
                        _ => finding,
                    }
                })
        }
    }
}
